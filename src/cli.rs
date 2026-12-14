use anyhow::Result;
use curofs::{mount, profiles::*};
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("version") => println!("CuroFS {}", env!("CARGO_PKG_VERSION")),
        Some("status") => {
            for p in load(&root())? {
                println!(
                    "{}: {} • {} klasör • {}",
                    p.letter,
                    p.name,
                    p.folders.len(),
                    if occupied(p.letter) {
                        "Harf kullanımda"
                    } else {
                        "Harf boş"
                    }
                )
            }
        }
        Some("doctor") => {
            let dir = std::env::var_os("ProgramFiles(x86)").unwrap_or_default();
            let mut ok = true;
            for path in [
                mount::tool(),
                std::path::PathBuf::from(dir).join(r"WinFsp\bin\winfsp-x64.dll"),
            ] {
                println!(
                    "{}: {}",
                    path.file_name().unwrap().to_string_lossy(),
                    if path.is_file() {
                        "OK"
                    } else {
                        ok = false;
                        "Eksik"
                    }
                );
            }
            if !ok {
                std::process::exit(1)
            }
        }
        _ => println!("curofs-cli.exe status | doctor | version"),
    }
    Ok(())
}
