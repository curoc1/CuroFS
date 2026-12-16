use crate::profiles::{Profile, occupied};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;
use zeroize::Zeroizing;
pub fn tool() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name("rclone.exe")
}
pub fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000)
        .args(["--config", "NUL"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("RCLONE_")
        {
            cmd.env_remove(k);
        }
    }
    cmd
}
fn obscure(exe: &Path, secret: &str) -> Result<Zeroizing<String>> {
    ensure!(
        !secret.contains(['\0', '\r', '\n']),
        "Parola satır sonu içeremez."
    );
    let mut child = command(exe)
        .args(["obscure", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("rclone çalıştırılamadı.")?;
    writeln!(child.stdin.take().unwrap(), "{secret}")?;
    let out = child.wait_with_output()?;
    ensure!(
        out.status.success() && !out.stdout.is_empty(),
        "Parola hazırlanamadı."
    );
    Ok(Zeroizing::new(
        String::from_utf8(out.stdout)?.trim().to_owned(),
    ))
}
pub fn upstreams(p: &Profile) -> String {
    p.folders
        .iter()
        .map(|f| format!("\"{}=source:{}\"", f.alias, f.path))
        .collect::<Vec<_>>()
        .join(" ")
}
pub struct Mount {
    child: Child,
    pub monitor: Monitor,
    pub letter: char,
}
#[derive(Clone)]
pub struct Monitor {
    port: u16,
    auth: Zeroizing<String>,
    pub letter: char,
}
impl Mount {
    pub fn start(p: &Profile, exe: &Path, root: &Path) -> Result<Self> {
        p.validate(true)?;
        ensure!(!occupied(p.letter), "Sürücü harfi kullanımda.");
        ensure!(
            !p.host_key.is_empty()
                && !p.algorithm.is_empty()
                && !p.algorithm.contains(char::is_whitespace)
                && STANDARD.decode(&p.host_key).is_ok(),
            "Sunucu anahtarı doğrulanmadı."
        );
        let dir = root.join("cache").join(p.id.simple().to_string());
        fs::create_dir_all(&dir)?;
        let known = dir.join("known_hosts");
        let host = if p.port == 22 {
            p.host.clone()
        } else {
            format!("[{}]:{}", p.host, p.port)
        };
        let alg = if p.algorithm.starts_with("rsa-sha2-") {
            "ssh-rsa"
        } else {
            p.algorithm.as_str()
        };
        fs::write(&known, format!("{host} {alg} {}\n", p.host_key))?;
        let pass = Zeroizing::new(
            Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string(),
        );
        let mut cmd = command(exe);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        // Keep the chosen path in the environment alongside the other SFTP settings.
        let probe = if let Some(path) = p.direct() {
            cmd.env("RCLONE_CONFIG_FOLDERS_TYPE", "alias")
                .env("RCLONE_CONFIG_FOLDERS_REMOTE", format!("source:{path}"));
            format!("{}:\\", p.letter)
        } else {
            cmd.env("RCLONE_CONFIG_FOLDERS_TYPE", "combine")
                .env("RCLONE_CONFIG_FOLDERS_UPSTREAMS", upstreams(p));
            format!("{}:\\{}", p.letter, p.folders[0].alias)
        };
        cmd.args([
            "mount",
            "folders:",
            &format!("{}:", p.letter),
            "--volname",
            &p.name,
            "--vfs-cache-mode",
            "writes",
            "--vfs-write-back",
            "1s",
            "--cache-dir",
        ])
        .arg(&dir)
        .args([
            "--dir-cache-time",
            "15s",
            "--rc",
            "--rc-addr",
            &format!("127.0.0.1:{port}"),
            "--rc-user",
            "curofs",
            "--contimeout",
            "10s",
            "--timeout",
            "30s",
            "--retries",
            "1",
            "--no-console",
        ])
        .env("RCLONE_RC_PASS", pass.as_str())
        .env("RCLONE_CONFIG_SOURCE_TYPE", "sftp")
        .env("RCLONE_CONFIG_SOURCE_HOST", &p.host)
        .env("RCLONE_CONFIG_SOURCE_PORT", p.port.to_string())
        .env("RCLONE_CONFIG_SOURCE_USER", &p.username)
        .env("RCLONE_CONFIG_SOURCE_SHELL_TYPE", "none")
        .env("RCLONE_CONFIG_SOURCE_DISABLE_HASHCHECK", "true")
        .env("RCLONE_CONFIG_SOURCE_KNOWN_HOSTS_FILE", &known)
        .env(
            "RCLONE_CONFIG_SOURCE_HOST_KEY_ALGORITHMS",
            if alg == "ssh-rsa" {
                "rsa-sha2-512 rsa-sha2-256"
            } else {
                alg
            },
        );
        if p.read_only {
            cmd.arg("--read-only");
        }
        if !p.key_file.is_empty() {
            cmd.env("RCLONE_CONFIG_SOURCE_KEY_FILE", &p.key_file);
        }
        if !p.protected_secret.is_empty() {
            let masked = obscure(exe, &p.secret()?)?;
            cmd.env(
                if p.key_file.is_empty() {
                    "RCLONE_CONFIG_SOURCE_PASS"
                } else {
                    "RCLONE_CONFIG_SOURCE_KEY_FILE_PASS"
                },
                masked.as_str(),
            );
        }
        drop(listener);
        let child = cmd
            .spawn()
            .context("rclone başlatılamadı. Kurulumu kontrol et.")?;
        drop(cmd);
        let auth = Zeroizing::new(STANDARD.encode(format!("curofs:{}", pass.as_str())));
        let mut m = Self {
            child,
            monitor: Monitor {
                port,
                auth,
                letter: p.letter,
            },
            letter: p.letter,
        };
        let now = Instant::now();
        while now.elapsed() < Duration::from_secs(32) && m.running() {
            thread::sleep(Duration::from_millis(80));
            if occupied(m.letter) && Path::new(&probe).is_dir() && m.call("core/version").is_ok() {
                return Ok(m);
            }
        }
        if m.running() {
            // No mounted volume is force-terminated.
            if !occupied(m.letter) {
                let _ = m.child.kill();
                let _ = m.child.wait();
            } else {
                m.stop()?;
            }
        }
        bail!("Disk bağlanamadı. WinFsp, SFTP erişimi ve harfi kontrol et.")
    }
    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    fn call(&self, endpoint: &str) -> Result<Value> {
        self.monitor.call(endpoint)
    }
    pub fn healthy(&self, p: &Profile) -> bool {
        self.monitor.healthy(p)
    }
}
impl Monitor {
    fn call(&self, endpoint: &str) -> Result<Value> {
        self.request(endpoint, "{}")
    }
    pub fn healthy(&self, p: &Profile) -> bool {
        if !occupied(self.letter) {
            return false;
        }
        p.folders.iter().all(|f| {
            let body =
                serde_json::json!({"fs":"source:/", "remote":f.path.trim_start_matches('/')})
                    .to_string();
            self.request("operations/stat", &body)
                .is_ok_and(|v| v["item"]["IsDir"] == true)
        })
    }
    fn request(&self, endpoint: &str, data: &str) -> Result<Value> {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let timeout = Duration::from_secs(5);
        let mut conn = TcpStream::connect_timeout(&addr, timeout)?;
        conn.set_read_timeout(Some(timeout))?;
        conn.set_write_timeout(Some(timeout))?;
        write!(
            conn,
            "POST /{endpoint} HTTP/1.0\r\nHost: {addr}\r\nAuthorization: Basic {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",
            self.auth.as_str(),
            data.len()
        )?;
        let mut response = String::new();
        conn.take(4 * 1024 * 1024).read_to_string(&mut response)?;
        let (headers, body) = response
            .split_once("\r\n\r\n")
            .context("Disk yanıt vermedi.")?;
        ensure!(
            headers.split_whitespace().nth(1) == Some("200"),
            "Disk işlemi reddedildi."
        );
        Ok(serde_json::from_str(body)?)
    }
}
impl Mount {
    pub fn stop(&mut self) -> Result<()> {
        if !self.running() {
            return Ok(());
        }
        // Let normal write-back finish without asking the user to click again.
        // Never force an unmount when RC cannot confirm it is safe.
        let started = Instant::now();
        loop {
            let transfers = self.call("core/stats")?;
            let stats = self.call("vfs/stats")?;
            if idle(&transfers, &stats) {
                break;
            }
            ensure!(
                started.elapsed() < Duration::from_secs(8),
                "Açık dosya veya bekleyen aktarım var. Dosyaları kapatıp tekrar dene."
            );
            thread::sleep(Duration::from_millis(400));
        }
        self.call("core/quit")?;
        for _ in 0..100 {
            if !self.running() && !occupied(self.letter) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        bail!("Diskin kapandığı doğrulanamadı.")
    }
}
pub fn idle(activity: &Value, stats: &Value) -> bool {
    !activity["transferring"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
        && stats["inUse"].as_u64().is_some_and(|v| v <= 1)
        && ["uploadsQueued", "uploadsInProgress", "erroredFiles"]
            .iter()
            .all(|k| stats["diskCache"][k].as_u64() == Some(0))
}
