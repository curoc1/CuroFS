use anyhow::{Result, ensure};
use curofs::{
    mount::{Mount, command, idle, upstreams},
    profiles::*,
    ssh::visit,
};
use serde_json::json;
use std::{
    fs,
    net::{Ipv4Addr, TcpListener},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::Duration,
};
use uuid::Uuid;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("CuroFS-rust-{}", Uuid::new_v4()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn example() -> Profile {
    Profile {
        name: "Test".into(),
        host: "127.0.0.1".into(),
        username: "demo".into(),
        protected_secret: protect(&Uuid::new_v4().to_string()).unwrap(),
        folders: vec![
            Folder {
                alias: "Bir".into(),
                path: "/one".into(),
            },
            Folder {
                alias: "İki dizin".into(),
                path: "/two words".into(),
            },
        ],
        ..Profile::default()
    }
}
#[test]
fn multiple_mappings() {
    let mut p = example();
    assert_eq!(
        upstreams(&p),
        r#""Bir=source:/one" "İki dizin=source:/two words""#
    );
    for i in 0..1000 {
        p.folders.push(Folder {
            alias: format!("f{i}"),
            path: format!("/p{i}"),
        })
    }
    p.validate(true).unwrap();
}
#[test]
fn invalid_paths() {
    for (alias, path) in [
        ("NUL", "/ok"),
        ("a=b", "/ok"),
        ("x", "../a"),
        ("x", "/a/../b"),
        ("Bir", "/b"),
        ("x", "/path\" extra=y"),
    ] {
        let mut p = example();
        p.folders.push(Folder {
            alias: alias.into(),
            path: path.into(),
        });
        assert!(p.validate(true).is_err());
    }
}
#[test]
fn dpapi_round_trip() {
    let tmp = Temp::new();
    let p = example();
    save(&tmp.0, &[p.clone()]).unwrap();
    let list = load(&tmp.0).unwrap();
    assert!(p.secret().unwrap().as_str() == list[0].secret().unwrap().as_str());
    assert!(
        !fs::read_to_string(tmp.0.join("servers.json"))
            .unwrap()
            .contains(p.secret().unwrap().as_str())
    );
    assert!(save(&tmp.0, &[p.clone(), p]).is_err());
    assert_eq!(load(&tmp.0).unwrap().len(), 1);
}
#[test]
fn refuses_bad_secret() {
    let mut p = example();
    p.protected_secret = "YQ==".into();
    assert!(p.secret().is_err());
}
#[test]
fn protects_pending_writes() {
    let mut stats =
        json!({"inUse":1,"diskCache":{"uploadsQueued":0,"uploadsInProgress":0,"erroredFiles":0}});
    assert!(idle(&json!({}), &stats));
    assert!(!idle(&json!({"transferring":[{}]}), &stats));
    for key in ["uploadsQueued", "uploadsInProgress", "erroredFiles"] {
        stats["diskCache"][key] = json!(1);
        assert!(!idle(&json!({}), &stats));
        stats["diskCache"][key] = json!(0);
    }
    assert!(!idle(&json!({}), &json!({})));
}
#[test]
fn no_host_injection() {
    for s in ["a\nb", "server;", "-x --config", "a,b", "", "host/dir"] {
        let mut p = example();
        p.host = s.to_string();
        assert!(p.validate(false).is_err());
    }
}
#[test]
#[ignore = "requires a synthetic v1 DPAPI record"]
fn read_v1() -> Result<()> {
    let path = PathBuf::from(std::env::var("CUROFS_V1_FIXTURE")?);
    let list = load(&path)?;
    ensure!(
        list.len() == 1
            && list[0].secret()?.as_str() == "CuroFS test Ş"
            && list[0].folders.len() == 2
    );
    let tmp = Temp::new();
    save(&tmp.0, &list)?;
    ensure!(load(&tmp.0)?[0].protected_secret == list[0].protected_secret);
    Ok(())
}
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn server(exe: &Path, root: &Path, letter: char, key: bool) -> Result<(Server, Profile)> {
    let data = root.join("data");
    for dir in ["one", "two words"] {
        fs::create_dir_all(data.join(dir))?;
    }
    fs::write(data.join("one/read.txt"), letter.to_string())?;
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    let mut p = Profile {
        letter,
        port,
        ..example()
    };
    let authorized = root.join("keys");
    let secret = p.secret()?;
    if key {
        let key = root.join("ed25519");
        ensure!(
            Command::new("ssh-keygen.exe")
                .creation_flags(0x08000000)
                .args(["-q", "-t", "ed25519", "-N", "", "-f"])
                .arg(&key)
                .status()?
                .success()
        );
        fs::copy(key.with_extension("pub"), &authorized)?;
        p.key_file = key.to_string_lossy().to_string();
        p.protected_secret.clear();
    } else {
        fs::write(&authorized, "")?;
    }
    let proc = command(exe)
        .args(["serve", "sftp"])
        .arg(data)
        .args([
            "--addr",
            &format!("127.0.0.1:{port}"),
            "--user",
            &p.username,
            "--cache-dir",
        ])
        .arg(root)
        .arg("--authorized-keys")
        .arg(authorized)
        .env("RCLONE_PASS", secret.as_str())
        .spawn()?;
    Ok((Server(proc), p))
}
#[test]
#[ignore = "requires WinFsp and rclone"]
fn real_drives() -> Result<()> {
    let exe = PathBuf::from(std::env::var("CUROFS_TEST_RCLONE")?);
    let letters: Vec<_> = "YXWVUTSRQPONMLKJ"
        .chars()
        .filter(|l| !occupied(*l))
        .take(2)
        .collect();
    ensure!(letters.len() == 2);
    let one = Temp::new();
    let two = Temp::new();
    let (_sa, mut pa) = server(&exe, &one.0, letters[0], false)?;
    let (_sb, mut pb) = server(&exe, &two.0, letters[1], true)?;
    thread::sleep(Duration::from_secs(3));
    ensure!(visit(&mut pa, None, |_| false).is_err());
    for p in [&mut pa, &mut pb] {
        let mut home = p.clone();
        home.folders.clear();
        ensure!(visit(&mut home, None, |_| true).is_err());
        let listing = visit(&mut home, Some(String::new()), |f| f.starts_with("SHA256:"))?.unwrap();
        ensure!(listing.dir == "/" && home.folders.is_empty());
        visit(p, None, |_| true)?;
        let dirs = visit(p, Some("/".into()), |_| false)?.unwrap();
        ensure!(dirs.children.contains(&"two words".to_string()));
        let mut changed = p.clone();
        changed.host_key = "bad".into();
        ensure!(
            visit(&mut changed, None, |_| true)
                .err()
                .unwrap()
                .to_string()
                .contains("kimliği değişti")
        );
    }
    let mut bad = pa.clone();
    bad.protected_secret = protect("wrong")?;
    ensure!(visit(&mut bad, None, |_| true).is_err());
    save(&one.0, &[pa, pb])?;
    let profiles = load(&one.0)?;
    let mut mounts = Vec::new();
    let result = (|| -> Result<()> {
        for p in &profiles {
            mounts.push(Mount::start(p, &exe, &one.0)?);
        }
        ensure!(mounts.iter_mut().all(|m| m.running() && occupied(m.letter)));
        for (p, m) in profiles.iter().zip(&mounts) {
            ensure!(m.healthy(p), "Remote folders not healthy");
        }
        for p in &profiles {
            let l = p.letter;
            ensure!(fs::read_to_string(format!(r"{l}:\Bir\read.txt"))? == l.to_string());
            fs::write(format!(r"{l}:\İki dizin\write.txt"), format!("Windows {l}"))?;
        }
        for (p, dir) in profiles.iter().zip([&one.0, &two.0]) {
            let file = dir.join("data/two words/write.txt");
            for _ in 0..80 {
                if file.is_file() {
                    break;
                }
                thread::sleep(Duration::from_millis(150));
            }
            ensure!(fs::read_to_string(file)? == format!("Windows {}", p.letter));
        }
        Ok(())
    })();
    thread::sleep(Duration::from_secs(2));
    for m in &mut mounts {
        m.stop()?;
        ensure!(!occupied(m.letter));
    }
    result?;
    let mut ro = profiles[0].clone();
    ro.read_only = true;
    let mut m = Mount::start(&ro, &exe, &one.0)?;
    let blocked = fs::write(format!(r"{}:\Bir\blocked.txt", ro.letter), "denied").is_err();
    m.stop()?;
    ensure!(blocked && !one.0.join("data/one/blocked.txt").exists());

    let mut p = profiles[0].clone();
    let drive = PathBuf::from(format!(r"{}:\", p.letter));
    for (path, alias, expected, ro) in [
        ("/", "", "one/read.txt", false),
        ("/one", "", "read.txt", false),
        ("/two words", "", "write.txt", true),
        ("/one", "Kök", "Kök/read.txt", false),
    ] {
        p.read_only = ro;
        p.folders = vec![Folder {
            path: path.into(),
            alias: alias.into(),
        }];
        visit(&mut p, None, |_| false)?;
        let mut mount = Mount::start(&p, &exe, &one.0)?;
        let check = (|| -> Result<()> {
            ensure!(mount.healthy(&p), "health {path}");
            let output = fs::read_to_string(drive.join(expected))?;
            ensure!(output.ends_with(p.letter));
            ensure!(drive.join("Kök").exists() != alias.is_empty());
            if path == "/one" && alias.is_empty() {
                ensure!(!drive.join("one").exists());
                fs::write(drive.join("direct.txt"), "direct")?;
                for _ in 0..50 {
                    if one.0.join("data/one/direct.txt").exists() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(150));
                }
                ensure!(fs::read_to_string(one.0.join("data/one/direct.txt"))? == "direct");
            }
            if ro {
                ensure!(fs::write(drive.join("blocked.txt"), "denied").is_err());
            }
            Ok(())
        })();
        mount.stop()?;
        ensure!(!occupied(p.letter));
        check?;
    }
    Ok(())
}
#[test]
fn pasted_connections() -> Result<()> {
    for (a, u, port, h) in [
        ("ssh://ada@sample.net:2200/", "ada", 2200, "sample.net"),
        ("sftp://ada@[2001:db8::1]:2222", "ada", 2222, "2001:db8::1"),
        ("sample.net", "demo", 22, "sample.net"),
        ("[::1]", "demo", 22, "::1"),
        ("::1", "demo", 22, "::1"),
        ("HOST:8022", "demo", 8022, "host"),
    ] {
        assert_eq!(
            endpoint(a, "demo", 22)?,
            (h.to_string(), u.to_string(), port)
        )
    }
    for a in [
        "a:0",
        "a:70000",
        "[a]",
        "u:password@host",
        "ssh://u@host/data",
        "a:-1",
    ] {
        assert!(endpoint(a, "demo", 22).is_err());
    }
    Ok(())
}
#[test]
fn windows_linux_paths() {
    for s in [r"C:\Users\Ada", "C:/Users/Ada", "/C:/Users/Ada"] {
        assert_eq!(remote_path(s), "/C:/Users/Ada");
    }
    assert_eq!(remote_path("/home/ada"), "/home/ada");
}
#[test]
fn intentional_detach_survives_restart() -> Result<()> {
    let t = Temp::new();
    let mut p = example();
    let mut list = vec![];
    for wanted in [true, false, true] {
        p.auto_mount = wanted;
        persist(&t.0, &mut list, p.clone())?;
        let disk = load(&t.0)?;
        assert_eq!(disk.len(), 1);
        assert_eq!(disk[0].auto_mount, wanted);
        assert!(disk[0].secret()?.as_str() == p.secret()?.as_str());
    }
    Ok(())
}

// Optional fixture: a private loopback SSH transport backed by the OS sftp-server.
#[test]
#[ignore = "requires CUROFS_OS_* loopback fixture"]
fn native_sftp() -> Result<()> {
    let tmp = Temp::new();
    let exe = PathBuf::from(std::env::var("CUROFS_TEST_RCLONE")?);
    let mut p = Profile {
        port: std::env::var("CUROFS_OS_PORT")?.parse()?,
        protected_secret: protect(&std::env::var("CUROFS_OS_SECRET")?)?,
        letter: "YXWVUTSRQPONMLKJ".chars().find(|c| !occupied(*c)).unwrap(),
        folders: vec![],
        ..example()
    };
    let fingerprint = std::env::var("CUROFS_OS_FP")?;
    let dir = visit(&mut p, Some(String::new()), move |k| k == fingerprint)?.unwrap();
    ensure!(
        dir.children.contains(&"fixture".to_owned()),
        "unexpected working directory"
    );
    ensure!(p.folders.is_empty());
    p.folders.push(Folder {
        alias: String::new(),
        path: dir.dir.clone(),
    });
    visit(&mut p, None, |_| false)?;
    let mut m = Mount::start(&p, &exe, &tmp.0)?;
    let result = (|| -> Result<()> {
        ensure!(m.healthy(&p), "remote health");
        let base = PathBuf::from(format!(r"{}:\fixture", p.letter));
        ensure!(fs::read_to_string(base.join("source.txt"))? == "CuroFS");
        fs::write(base.join("test.txt"), "passed")?;
        thread::sleep(Duration::from_secs(3));
        Ok(())
    })();
    m.stop()?;
    result
}

#[test]
fn explicit_drive_and_folders_required() -> Result<()> {
    let mut r = Review::default();
    let mut p = example();
    p.host_key.clear();
    assert!(
        r.prepare(&p, "V", "Test", false, p.folders.clone())
            .is_err()
    );
    p.host_key = "verified".into();
    p.algorithm = "ssh-ed25519".into();
    for letter in ["", "V:", "v", "C", "1", "AB"] {
        assert!(
            r.prepare(&p, letter, "Test", false, p.folders.clone())
                .is_err()
        );
    }
    assert!(r.prepare(&p, "V", "Test", false, vec![]).is_err());
    let mut copy = p.folders[0].clone();
    copy.alias = "Copy".into();
    assert!(
        r.prepare(&p, "V", "Test", false, vec![p.folders[0].clone(), copy])
            .is_err()
    );
    assert!(r.snapshot().is_err());
    Ok(())
}
#[test]
fn review_is_one_time_and_immutable() -> Result<()> {
    let mut r = Review::default();
    let mut p = example();
    p.host_key = "verified".into();
    p.algorithm = "ssh-ed25519".into();
    let prepare = |r: &mut Review| r.prepare(&p, "W", "Seçim", true, p.folders.clone());
    let old = prepare(&mut r)?;
    r.clear();
    assert!(r.confirm(old).is_err());
    let _ = prepare(&mut r)?;
    assert!(r.confirm(old).is_err());
    let token = prepare(&mut r)?;
    let result = r.confirm(token)?;
    assert!(
        result.read_only
            && result.letter == 'W'
            && result.folders == p.folders
            && result.id == p.id
    );
    assert!(r.confirm(token).is_err());
    Ok(())
}

#[test]
fn direct_and_legacy_single_folder_roundtrip() -> Result<()> {
    let mut p = example();
    p.folders.truncate(1);
    let tmp = Temp::new();
    save(&tmp.0, &[p.clone()])?;
    ensure!(load(&tmp.0)?[0].direct().is_none());
    p.host_key = "test".into();
    p.algorithm = "ssh-ed25519".into();
    p.folders[0].alias.clear();
    let mut review = Review::default();
    let token = review.prepare(&p, "V", "Disk", false, p.folders.clone())?;
    save(&tmp.0, &[review.confirm(token)?])?;
    ensure!(load(&tmp.0)?[0].direct() == Some("/one"));
    p.folders.push(example().folders[1].clone());
    ensure!(p.validate(true).is_err());
    p.folders.truncate(1);
    p.folders[0].path = "/../".into();
    ensure!(p.validate(true).is_err());
    Ok(())
}
