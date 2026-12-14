#![windows_subsystem = "windows"]
mod ui;
mod view;
use curofs::wide;
use sha2::{Digest, Sha256};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    System::{
        Com::Urlmon::URLDownloadToFileW, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW,
    },
    UI::WindowsAndMessaging::*,
};
fn prerequisite(verify: bool) -> anyhow::Result<i32> {
    let url = "https://github.com/winfsp/winfsp/releases/download/v2.2/winfsp-2.2.26323.msi";
    let path = std::env::temp_dir().join(format!("{}.msi", uuid::Uuid::new_v4()));
    let value = unsafe {
        URLDownloadToFileW(
            null_mut(),
            wide(url).as_ptr(),
            wide(&path.to_string_lossy()).as_ptr(),
            0,
            null_mut(),
        )
    };
    anyhow::ensure!(value == 0, "WinFsp indirilemedi.");
    let res = (|| -> anyhow::Result<i32> {
        use std::os::windows::fs::OpenOptionsExt;
        let mut input = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)?;
        let mut hasher = Sha256::new();
        std::io::copy(&mut input, &mut hasher)?;
        anyhow::ensure!(
            format!("{:x}", hasher.finalize())
                == "36ce01f9eedbbe6842b7fb4bedc79d7d4f71983e8aceb6877b46a07b331c7e19",
            "SHA256"
        );
        if verify {
            return Ok(0);
        }
        let msi = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32/msiexec.exe");
        Ok(std::process::Command::new(msi)
            .arg("/i")
            .arg(&path)
            .arg("/norestart")
            .status()?
            .code()
            .unwrap_or(1))
    })();
    let _ = std::fs::remove_file(path);
    res
}
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--verify-winfsp" || arg == "--install-winfsp" {
        std::process::exit(prerequisite(arg == "--verify-winfsp").unwrap_or(1))
    }
    unsafe {
        let lock = CreateMutexW(null(), 1, wide(r"Local\CuroFS.Desktop").as_ptr());
        if lock.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if arg != "--startup" {
                let h = FindWindowW(wide("#32770").as_ptr(), wide("CuroFS").as_ptr());
                if !h.is_null() {
                    ShowWindow(h, SW_RESTORE);
                    SetForegroundWindow(h);
                }
            }
            return;
        }
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
        let h = GetModuleHandleW(null());
        let rc = DialogBoxParamW(h, 100usize as _, null_mut(), Some(ui::dialog), 0);
        if rc == -1 {
            MessageBoxW(
                null_mut(),
                wide("CuroFS arayüzü başlatılamadı.").as_ptr(),
                wide("CuroFS").as_ptr(),
                MB_ICONERROR,
            );
        }
    }
}
