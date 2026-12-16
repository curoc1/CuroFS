use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::LocalFree, Security::Cryptography::*, Storage::FileSystem::GetLogicalDrives,
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Folder {
    pub alias: String,
    pub path: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub key_file: String,
    pub protected_secret: String,
    pub host_key: String,
    pub algorithm: String,
    pub letter: char,
    pub auto_mount: bool,
    pub read_only: bool,
    pub folders: Vec<Folder>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: String::new(),
            host: String::new(),
            port: 22,
            username: String::new(),
            key_file: String::new(),
            protected_secret: String::new(),
            host_key: String::new(),
            algorithm: String::new(),
            letter: 'V',
            auto_mount: true,
            read_only: false,
            folders: vec![],
        }
    }
}
fn dpapi(input: &[u8], encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    if input.is_empty() {
        return Ok(Zeroizing::new(vec![]));
    }
    let blob = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // The DPAPI output buffer is owned by LocalAlloc, independent of the borrowed input.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &blob,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &blob,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        ensure!(
            ok != 0 && !out.pbData.is_null(),
            "Bu Windows hesabı kayıtlı parolayı açamadı. Parolayı yeniden gir."
        );
        let data = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let value = Zeroizing::new(data.to_vec());
        data.zeroize();
        LocalFree(out.pbData.cast());
        Ok(value)
    }
}
pub fn protect(secret: &str) -> Result<String> {
    Ok(STANDARD.encode(dpapi(secret.as_bytes(), true)?.as_slice()))
}
pub fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("CuroFS")
}
pub fn occupied(c: char) -> bool {
    !c.is_ascii_uppercase() || (unsafe { GetLogicalDrives() } & (1 << (c as u8 - b'A')) != 0)
}
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.trim_matches([' ', '.']) == s
        && !s
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*="#.contains(c))
        && !matches!(
            s.split('.')
                .next()
                .unwrap_or("")
                .to_ascii_uppercase()
                .as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
}
impl Folder {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.alias.is_empty() || valid_name(&self.alias),
            "Windows klasör adı geçersiz."
        );
        ensure!(
            self.path.starts_with('/')
                && !self
                    .path
                    .chars()
                    .any(|c| c.is_control() || c == '"' || c == '\\')
                && !self.path.split('/').any(|s| matches!(s, "." | "..")),
            "Uzak yol / ile başlamalı ve tam dizin yolu olmalı."
        );
        Ok(())
    }
}
impl Profile {
    /// An empty alias maps one directory directly. Named legacy mappings keep their paths.
    pub fn direct(&self) -> Option<&str> {
        match self.folders.as_slice() {
            [folder] if folder.alias.is_empty() => Some(&folder.path),
            _ => None,
        }
    }

    pub fn secret(&self) -> Result<Zeroizing<String>> {
        let bytes = dpapi(&STANDARD.decode(&self.protected_secret)?, false)?;
        Ok(Zeroizing::new(std::str::from_utf8(&bytes)?.to_owned()))
    }
    pub fn validate(&self, folders: bool) -> Result<()> {
        let host = self.host.as_str();
        let valid = host.parse::<std::net::IpAddr>().is_ok()
            || (!host.is_empty()
                && host.len() <= 253
                && host.trim_end_matches('.').split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && label
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                }));
        ensure!(
            valid
                && self.port > 0
                && !self.username.trim().is_empty()
                && !self.username.chars().any(char::is_control),
            "Sunucu adresi, port ve kullanıcıyı kontrol et."
        );
        ensure!(
            !self.protected_secret.is_empty() || !self.key_file.is_empty(),
            "Parola gir veya SSH özel anahtarı seç."
        );
        if !self.key_file.is_empty() {
            let key = Path::new(&self.key_file);
            ensure!(
                key.is_absolute() && key.is_file(),
                "SSH özel anahtarı bulunamadı."
            )
        }
        if folders {
            ensure!(
                self.letter.is_ascii_uppercase()
                    && valid_name(&self.name)
                    && self.name.chars().count() <= 32,
                "Disk adını ve harfini kontrol et."
            );
            ensure!(!self.folders.is_empty(), "Klasör ekle.");
            let mut names = HashSet::new();
            for f in &self.folders {
                f.validate()?;
                ensure!(
                    self.folders.len() == 1 || !f.alias.is_empty(),
                    "Birden fazla klasör için her birine ayrı bir ad ver."
                );
                ensure!(
                    names.insert(f.alias.to_lowercase()),
                    "Klasör adları farklı olmalı."
                )
            }
        }
        Ok(())
    }
}
pub fn load(dir: &Path) -> Result<Vec<Profile>> {
    let data = match fs::read(dir.join("servers.json")) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let profiles: Vec<Profile> =
        serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data))
            .context("Kayıtlar okunamadı. Dosya değiştirilmedi.")?;
    unique(&profiles)?;
    Ok(profiles)
}
fn unique(profiles: &[Profile]) -> Result<()> {
    let (mut ids, mut letters) = (HashSet::new(), HashSet::new());
    for p in profiles {
        if !ids.insert(p.id) || !letters.insert(p.letter) || !p.letter.is_ascii_uppercase() {
            bail!("Sunucu kimliği veya sürücü harfi çakışıyor.")
        }
    }
    Ok(())
}
pub fn save(dir: &Path, profiles: &[Profile]) -> Result<()> {
    unique(profiles)?;
    fs::create_dir_all(dir)?;
    let file = dir.join("servers.json");
    let temp = dir.join(format!("{}.tmp", Uuid::new_v4()));
    let mut w = fs::File::create_new(&temp)?;
    w.write_all(&serde_json::to_vec_pretty(profiles)?)?;
    w.sync_all()?;
    drop(w);
    fs::rename(temp, file).context("Bağlantı kaydedilemedi.")?;
    Ok(())
}

/// Accept pasted endpoints without interpreting a shell command or embedded password.
pub fn endpoint(address: &str, username: &str, port: u16) -> Result<(String, String, u16)> {
    let raw = address.trim();
    let raw = raw
        .strip_prefix("ssh://")
        .or_else(|| raw.strip_prefix("sftp://"))
        .unwrap_or(raw)
        .trim_end_matches('/');
    let (user, host) = match raw.rsplit_once('@') {
        Some((u, h)) => {
            ensure!(
                !u.contains([':', '/', '@']) && !u.is_empty(),
                "Adrese parola ekleme. Kullanıcı adı ve sunucu yeterli."
            );
            (u, h)
        }
        None => (username.trim(), raw),
    };
    let (host, explicit) = if let Some(part) = host.strip_prefix('[') {
        let (ip, end) = part
            .split_once(']')
            .context("IPv6 adresinin sonuna ] ekle.")?;
        ensure!(
            ip.parse::<std::net::Ipv6Addr>().is_ok(),
            "IPv6 adresini kontrol et."
        );
        (
            ip,
            if end.is_empty() {
                None
            } else {
                Some(
                    end.strip_prefix(':')
                        .context("Portu iki noktadan sonra yaz.")?,
                )
            },
        )
    } else if host.matches(':').count() == 1 {
        let (h, p) = host.split_once(':').unwrap();
        (h, Some(p))
    } else {
        (host, None)
    };
    let port = explicit
        .map(str::parse::<u16>)
        .transpose()
        .context("Port 1 ile 65535 arasında olmalı.")?
        .unwrap_or(port);
    ensure!(port > 0, "Port 1 ile 65535 arasında olmalı.");
    ensure!(
        !host.is_empty() && !host.contains('/'),
        "Yalnızca sunucu adresini gir. Klasörü aşağıdan seçebilirsin."
    );
    ensure!(!user.is_empty(), "SSH kullanıcı adını gir.");
    Ok((host.to_ascii_lowercase(), user.to_owned(), port))
}

pub fn remote_path(input: &str) -> String {
    let bare = input.strip_prefix('/').unwrap_or(input);
    let b = bare.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\') {
        return format!("/{}", bare.replace('\\', "/"));
    }
    input.to_owned()
}

pub fn persist(dir: &Path, list: &mut Vec<Profile>, p: Profile) -> Result<()> {
    let mut next = list.clone();
    if let Some(old) = next.iter_mut().find(|x| x.id == p.id) {
        *old = p
    } else {
        next.push(p)
    }
    save(dir, &next)?;
    *list = next;
    Ok(())
}

/// Only a reviewed snapshot may be submitted. No fallback letter or folder.
#[derive(Default)]
pub struct Review(Option<(Uuid, Profile)>);
impl Review {
    pub fn clear(&mut self) {
        self.0 = None;
    }
    pub fn prepare(
        &mut self,
        verified: &Profile,
        letter: &str,
        name: &str,
        read_only: bool,
        mut folders: Vec<Folder>,
    ) -> Result<Uuid> {
        self.clear();
        ensure!(
            !verified.host_key.is_empty() && !verified.algorithm.is_empty(),
            "Önce SSH bağlantısını doğrula."
        );
        ensure!(
            letter.len() == 1 && matches!(letter.as_bytes()[0], b'D'..=b'Z'),
            "Bir sürücü harfi seç."
        );
        ensure!(!folders.is_empty(), "En az bir klasör seç.");
        let mut paths = HashSet::new();
        for f in &mut folders {
            f.path = remote_path(&f.path);
            ensure!(
                paths.insert(f.path.trim_end_matches('/').to_owned()),
                "Aynı klasörü iki kez seçtin."
            );
        }
        let mut p = verified.clone();
        p.name = if name.trim().is_empty() {
            p.host.replace(':', "-").chars().take(32).collect()
        } else {
            name.trim().to_owned()
        };
        p.letter = letter.chars().next().unwrap();
        p.folders = folders;
        p.read_only = read_only;
        p.auto_mount = true;
        p.validate(true)?;
        let token = Uuid::new_v4();
        self.0 = Some((token, p));
        Ok(token)
    }
    pub fn snapshot(&self) -> Result<&Profile> {
        self.0
            .as_ref()
            .map(|(_, p)| p)
            .context("Önce disk ayarlarını gözden geçir.")
    }
    pub fn confirm(&mut self, token: Uuid) -> Result<Profile> {
        let (expected, p) = self
            .0
            .take()
            .context("Önce disk ayarlarını gözden geçir.")?;
        ensure!(
            token == expected,
            "Seçim değişti. Ayarları tekrar kontrol et."
        );
        Ok(p)
    }
}
