use crate::profiles::{Folder, Profile, remote_path};
use anyhow::{Context, Result, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use russh::{
    client,
    keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, load_secret_key},
};
use russh_sftp::client::SftpSession;
use sha2::{Digest, Sha256};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

type HostPin = Arc<Mutex<Option<(String, String)>>>;
struct HostCheck {
    pin: HostPin,
    expected: String,
    confirm: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}
impl client::Handler for HostCheck {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        server: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let key = server.public_key();
        let Ok(raw) = key.to_bytes() else {
            return Ok(false);
        };
        let encoded = STANDARD.encode(&raw);
        let fingerprint = format!("SHA256:{}", STANDARD_NO_PAD.encode(Sha256::digest(&raw)));
        let mut pin = self.pin.lock().unwrap();
        let accept = if let Some((_, prior)) = pin.as_ref() {
            prior == &encoded
        } else if self.expected.is_empty() {
            (self.confirm)(&fingerprint)
        } else {
            self.expected == encoded
        };
        if accept {
            *pin = Some((key.algorithm().to_string(), encoded));
        }
        Ok(accept)
    }
}
pub struct Listing {
    pub dir: String,
    pub children: Vec<String>,
}
pub fn visit(
    p: &mut Profile,
    path: Option<String>,
    trust: impl Fn(&str) -> bool + Send + Sync + 'static,
) -> Result<Option<Listing>> {
    p.validate(false)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let pin = HostPin::default();
        let handler = HostCheck {
            pin: pin.clone(),
            expected: p.host_key.clone(),
            confirm: Arc::new(trust),
        };
        let mut config = client::Config::default();
        if !p.host_key.is_empty() {
            let expected = if p.algorithm.starts_with("rsa-sha2-") {
                "ssh-rsa"
            } else {
                p.algorithm.as_str()
            };
            config.preferred.key.to_mut().retain(|a| {
                a.to_string() == expected
                    || (expected == "ssh-rsa" && a.to_string().starts_with("rsa-sha2-"))
            });
        }
        let mut ssh = tokio::time::timeout(
            Duration::from_secs(30),
            client::connect(Arc::new(config), (p.host.as_str(), p.port), handler),
        )
        .await
        .context("SSH bağlantısı zaman aşımına uğradı.")?
        .map_err(|e| match e {
            russh::Error::UnknownKey if p.host_key.is_empty() =>
                anyhow::anyhow!("Sunucu kimliği onaylanmadı. Parola gönderilmedi."),
            russh::Error::UnknownKey =>
                anyhow::anyhow!("Sunucu kimliği değişti. Bağlantı durduruldu. Yöneticinle doğrula."),
            _ => anyhow::anyhow!("SSH bağlantısı kurulamadı. Adres ve portu kontrol et. Uzak bilgisayarda SSH açık olmalı.")
        })?;
        let (algorithm, host_key) = pin
            .lock()
            .unwrap()
            .clone()
            .context("Sunucu anahtarı doğrulanamadı.")?;
        p.algorithm = algorithm;
        p.host_key = host_key;
        tokio::time::timeout(Duration::from_secs(35), async {
            let secret = p.secret()?;
            let auth = if p.key_file.is_empty() {
                ssh.authenticate_password(p.username.as_str(), secret.as_str())
                    .await
            } else {
                let key =
                    load_secret_key(&p.key_file, (!secret.is_empty()).then_some(secret.as_str()))
                        .map_err(|_| {
                        anyhow::anyhow!("Özel anahtar dosyası veya anahtar parolası geçersiz.")
                    })?;
                let hash = ssh.best_supported_rsa_hash().await?.flatten();
                ssh.authenticate_publickey(
                    p.username.as_str(),
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash),
                )
                .await
            }
            .context("SSH girişi reddedildi.")?;
            ensure!(
                auth.success(),
                "Kullanıcı, parola veya özel anahtar geçersiz."
            );
            let channel = ssh.channel_open_session().await?;
            channel
                .request_subsystem(true, "sftp")
                .await
                .context("SFTP erişimi kapalı.")?;
            let sftp = SftpSession::new(channel.into_stream())
                .await
                .context("SFTP açılamadı.")?;
            if let Some(location) = path {
                let dir = sftp
                    .canonicalize(if location.is_empty() { "." } else { &location })
                    .await
                    .context("Uzak yol bulunamadı.")?;
                let dir = remote_path(&dir);
                let mut children: Vec<_> = sftp
                    .read_dir(dir.as_str())
                    .await
                    .context("Dizin okunamadı.")?
                    .filter(|e| e.file_type().is_dir())
                    .map(|e| e.file_name())
                    .filter(|n| !matches!(n.as_str(), "." | ".."))
                    .collect();
                children.sort();
                return Ok(Some(Listing { dir, children }));
            }
            if p.folders.is_empty() {
                p.folders.push(Folder {
                    alias: "Ev".into(),
                    path: remote_path(&sftp.canonicalize(".").await?),
                });
            }
            p.validate(true)?;
            for f in &p.folders {
                let meta = sftp
                    .metadata(f.path.as_str())
                    .await
                    .with_context(|| format!("Klasör açılamadı: {}", f.path))?;
                ensure!(meta.is_dir(), "Seçilen yol bir klasör değil.");
            }
            Ok(None)
        })
        .await
        .context("SFTP zaman aşımı.")?
    })
}
