//! Native Windows dialogs. UI state belongs to this thread. Workers only send owned values.
#![allow(unsafe_op_in_unsafe_fn)]
use anyhow::{Context, Result, ensure};
use curofs::{
    mount::{Mount, tool},
    profiles::*,
    ssh::{Listing, visit},
    wide,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ptr::null,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{CheckDlgButton, Dialogs::*, IsDlgButtonChecked, SetWindowTheme},
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::EnableWindow,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use winreg::{RegKey, enums::*};
use zeroize::Zeroizing;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TRAY: u32 = WM_APP + 10;
const DONE: u32 = WM_APP + 11;
thread_local! {
 static UI:RefCell<Option<App>>=const{RefCell::new(None)};
 static PICK:RefCell<Option<Picker>>=const{RefCell::new(None)};
}
#[derive(Clone, Copy)]
struct Win(HWND);
impl Win {
    fn get(self, id: i32) -> String {
        unsafe {
            let mut buf = vec![0u16; GetWindowTextLengthW(GetDlgItem(self.0, id)) as usize + 1];
            let n = GetDlgItemTextW(self.0, id, buf.as_mut_ptr(), buf.len() as i32);
            let text = String::from_utf16_lossy(&buf[..n as usize]);
            if id == 116 {
                use zeroize::Zeroize;
                buf.zeroize();
            }
            text
        }
    }
    fn set(self, id: i32, s: &str) {
        unsafe {
            SetDlgItemTextW(self.0, id, wide(s).as_ptr());
        }
    }
    fn msg(self, id: i32, msg: u32, w: usize, l: isize) -> isize {
        unsafe { SendDlgItemMessageW(self.0, id, msg, w, l) }
    }
    fn add(self, id: i32, s: &str) {
        self.msg(
            id,
            if id == 112 || id == 115 {
                CB_ADDSTRING
            } else {
                LB_ADDSTRING
            },
            0,
            wide(s).as_ptr() as _,
        );
    }
    fn enabled(self, id: i32, yes: bool) {
        unsafe {
            EnableWindow(GetDlgItem(self.0, id), yes as i32);
        }
    }
    fn show(self, id: i32, yes: bool) {
        unsafe {
            ShowWindow(GetDlgItem(self.0, id), if yes { SW_SHOW } else { SW_HIDE });
        }
    }
    fn check(self, id: i32, yes: bool) {
        unsafe {
            CheckDlgButton(self.0, id, yes as u32);
        }
    }
    fn checked(self, id: i32) -> bool {
        unsafe { IsDlgButtonChecked(self.0, id) != 0 }
    }
    fn ask(self, text: &str) -> bool {
        unsafe {
            MessageBoxW(
                self.0,
                wide(text).as_ptr(),
                wide("CuroFS").as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            ) == IDYES
        }
    }
    fn info(self, s: &str) {
        self.set(308, s);
    }
}
fn notify(h: usize) {
    unsafe {
        PostMessageW(h as HWND, DONE, 0, 0);
    }
}
fn startup() -> Result<RegKey> {
    Ok(RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?.0)
}
fn tray(w: Win, op: u32) {
    unsafe {
        let mut item = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: w.0,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(GetModuleHandleW(null()), 1usize as _),
            ..Default::default()
        };
        for (c, v) in item.szTip.iter_mut().zip(wide("CuroFS")) {
            *c = v;
        }
        Shell_NotifyIconW(op, &item);
        SendMessageW(w.0, WM_SETICON, 1, item.hIcon as _);
    }
}
enum Event {
    Started(Profile, bool, Result<Mount>),
    Stopped(Uuid, Mount, Result<()>),
    Browse(Profile, Result<Option<Listing>>),
}
struct App {
    w: Win,
    profiles: Vec<Profile>,
    draft: Profile,
    active: HashMap<Uuid, Mount>,
    work: HashSet<Uuid>,
    wanted: HashSet<Uuid>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    exiting: bool,
    font: HFONT,
    nav: HBRUSH,
    light: HBRUSH,
}
impl App {
    unsafe fn new(w: Win) -> Result<Self> {
        let profiles = load(&root())?;
        let (tx, rx) = channel();
        let size = GetDpiForWindow(w.0) as i32;
        let font = CreateFontW(
            -22 * size / 96,
            0,
            0,
            0,
            650,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        for id in [301, 304] {
            w.msg(id, WM_SETFONT, font as usize, 1);
        }
        w.add(115, "Parola");
        w.add(115, "SSH anahtarı");
        SetWindowTheme(GetDlgItem(w.0, 103), wide("").as_ptr(), wide("").as_ptr());
        w.check(103, startup()?.get_value::<String, _>("CuroFS").is_ok());

        let mut app = Self {
            w,
            profiles,
            draft: Profile::default(),
            active: HashMap::new(),
            work: HashSet::new(),
            wanted: HashSet::new(),
            tx,
            rx,
            exiting: false,
            font,
            nav: CreateSolidBrush(0x412910),
            light: CreateSolidBrush(0xfaf7f4),
        };
        app.select(0);
        tray(w, NIM_ADD);
        SetTimer(w.0, 1, 45000, None);
        for p in app.profiles.clone() {
            if p.auto_mount {
                app.wanted.insert(p.id);
                app.connect(p, false);
            }
        }
        if std::env::args().any(|a| a == "--startup") {
            PostMessageW(w.0, WM_CLOSE, 0, 0);
        }
        Ok(app)
    }
    fn select(&mut self, idx: usize) {
        self.draft = self.profiles.get(idx).cloned().unwrap_or_default();
        self.sidebar();
        let p = &mut self.draft;
        let w = self.w;
        w.set(110, &p.host);
        w.set(111, &p.port.to_string());
        w.set(113, &p.username);
        w.set(114, &p.name);
        w.set(116, "");
        w.set(120, "");
        w.set(121, "");
        w.check(126, p.auto_mount);
        w.check(127, p.read_only);
        w.msg(115, CB_SETCURSEL, (!p.key_file.is_empty()) as usize, 0);
        w.msg(112, CB_RESETCONTENT, 0, 0);
        let mut choice = 0;
        for c in "VWXYUTSRQPONMLKJIHGFEDCBAZ".chars() {
            if self.profiles.iter().any(|s| s.letter == c && s.id != p.id) {
                continue;
            }
            if occupied(c) && !(idx < self.profiles.len() && p.letter == c) {
                continue;
            }
            if p.letter == c {
                choice = w.msg(112, CB_GETCOUNT, 0, 0) as usize
            }
            w.add(112, &format!("{c}:"));
        }
        w.msg(112, CB_SETCURSEL, choice, 0);
        self.auth();
        self.folders();
        self.buttons();
        w.info(if self.active.contains_key(&self.draft.id) {
            "Düzenlemek için önce bağlantıyı kes."
        } else {
            "Klasör seçmezsen sunucudaki ev dizinin bağlanır."
        });
    }
    fn sidebar(&self) {
        self.w.msg(102, LB_RESETCONTENT, 0, 0);
        for (i, p) in self.profiles.iter().enumerate() {
            self.w.add(102, &format!("{}:  {}", p.letter, p.name));
            if p.id == self.draft.id {
                self.w.msg(102, LB_SETCURSEL, i, 0);
            }
        }
    }
    fn auth(&self) {
        let w = self.w;
        let key = w.msg(115, CB_GETCURSEL, 0, 0) == 1;
        unsafe {
            let mut r = RECT {
                left: 249,
                top: 130,
                right: if key { 389 } else { 493 },
                bottom: 147,
            };
            MapDialogRect(w.0, &mut r);
            MoveWindow(
                GetDlgItem(w.0, 116),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                1,
            );
        }
        w.show(117, key);
        w.set(
            117,
            if self.draft.key_file.is_empty() {
                "Anahtar seç"
            } else {
                "Anahtarı değiştir"
            },
        );
        w.set(
            306,
            if !self.draft.protected_secret.is_empty() {
                "Parola kayıtlı"
            } else if key {
                "Anahtar parolası (varsa)"
            } else {
                "Parola"
            },
        );
    }
    fn folders(&self) {
        self.w.msg(123, LB_RESETCONTENT, 0, 0);
        let width = self
            .draft
            .folders
            .iter()
            .map(|f| f.alias.len() + f.path.len() + 10)
            .max()
            .unwrap_or(0)
            * 9;
        self.w.msg(123, LB_SETHORIZONTALEXTENT, width, 0);
        for f in &self.draft.folders {
            self.w
                .add(123, &format!("{}     →     {}", f.alias, f.path));
        }
    }
    fn buttons(&self) {
        let w = self.w;
        let id = self.draft.id;
        let busy = self.work.contains(&id);
        let on = self.active.contains_key(&id);
        let edit = !on && !busy && !self.exiting;
        w.enabled(101, !busy);
        w.enabled(102, !busy);
        for i in [
            110, 111, 112, 113, 114, 115, 116, 117, 120, 121, 122, 124, 125, 126, 127, 130,
        ] {
            w.enabled(i, edit);
        }
        w.enabled(105, on && !busy);
        w.enabled(131, !busy && (on || self.wanted.contains(&id)));
        w.enabled(132, edit && self.profiles.iter().any(|p| p.id == id));
        let label = if self.draft.name.is_empty() {
            "Sunucu ekle".into()
        } else {
            format!(
                "{}  ·  {}:   {}",
                self.draft.name,
                self.draft.letter,
                if busy {
                    "Bekleniyor"
                } else if on {
                    "Bağlı"
                } else {
                    "Bağlı değil"
                }
            )
        };
        if w.get(304) != label {
            w.set(304, &label);
        }
    }
    fn read(&self) -> Result<Profile> {
        let w = self.w;
        let mut p = self.draft.clone();
        p.host = w.get(110).trim().to_string();
        p.port = w
            .get(111)
            .parse()
            .context("Port 1–65535 arasında olmalı.")?;
        p.username = w.get(113).trim().to_string();
        p.letter = w.get(112).chars().next().context("Boş sürücü harfi yok.")?;
        p.name = w.get(114).trim().into();
        if p.name.is_empty() {
            p.name = if valid_name(&p.host) && p.host.len() <= 32 {
                p.host.clone()
            } else {
                "CuroFS".into()
            };
        }
        p.auto_mount = w.checked(126);
        p.read_only = w.checked(127);
        if w.msg(115, CB_GETCURSEL, 0, 0) == 0 {
            p.key_file.clear();
        } else {
            ensure!(!p.key_file.is_empty(), "SSH anahtar dosyası seç.");
        }
        let changed = p.host != self.draft.host || p.port != self.draft.port;
        if changed {
            p.host_key.clear();
            p.algorithm.clear();
        }
        let secret = Zeroizing::new(w.get(116));
        if !secret.is_empty()
            || changed
            || p.username != self.draft.username
            || p.key_file != self.draft.key_file
        {
            p.protected_secret = protect(&secret)?;
        }
        p.validate(false)?;
        Ok(p)
    }
    fn add(&mut self, path: String, alias: String) -> Result<()> {
        let path = path.trim().to_owned();
        let mut alias = alias.trim().to_owned();
        if alias.is_empty() {
            alias = path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .into();
            if alias.is_empty() {
                alias = "Kök".into();
            }
        }
        let f = Folder { alias, path };
        f.validate()?;
        ensure!(
            !self
                .draft
                .folders
                .iter()
                .any(|x| x.alias.to_lowercase() == f.alias.to_lowercase()),
            "Bu klasör adı zaten kullanılıyor. Farklı bir Windows adı gir."
        );
        self.draft.folders.push(f);
        self.folders();
        self.w.set(120, "");
        self.w.set(121, "");
        Ok(())
    }
    fn begin(&mut self, id: Uuid) -> (Sender<Event>, usize) {
        self.work.insert(id);
        self.buttons();
        (self.tx.clone(), self.w.0 as usize)
    }
    fn connect(&mut self, mut p: Profile, save: bool) {
        let (tx, h) = self.begin(p.id);
        let host = format!("{}:{}", p.host, p.port);
        self.w.info("SSH bağlantısı doğrulanıyor…");
        thread::spawn(move || {
            let result = visit(&mut p, None, move |f| save && trust(h, &host, f))
                .and_then(|_| Mount::start(&p, &tool(), &root()));
            let _ = tx.send(Event::Started(p, save, result));
            notify(h);
        });
    }
    fn disconnect(&mut self, id: Uuid) {
        self.wanted.remove(&id);
        if let Some(mut m) = self.active.remove(&id) {
            let (tx, h) = self.begin(id);
            thread::spawn(move || {
                let res = m.stop();
                let _ = tx.send(Event::Stopped(id, m, res));
                notify(h);
            });
        } else {
            self.buttons();
            self.w.info("Yeniden bağlanma durduruldu.");
        }
    }
    fn done(&mut self) -> Result<()> {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Started(p, store, res) => {
                    self.work.remove(&p.id);
                    match res {
                        Ok(m) => {
                            self.active.insert(p.id, m);
                            self.wanted.insert(p.id);
                            if store {
                                let mut list = self.profiles.clone();
                                if let Some(item) = list.iter_mut().find(|x| x.id == p.id) {
                                    *item = p.clone();
                                } else {
                                    list.push(p.clone());
                                }
                                if let Err(e) = save(&root(), &list) {
                                    self.disconnect(p.id);
                                    return Err(e);
                                }
                                self.profiles = list;
                                if p.id == self.draft.id {
                                    self.draft = p.clone();
                                    self.w.set(116, "");
                                    self.auth();
                                    self.folders();
                                }
                                self.sidebar();
                            }
                            self.w.info(&format!(
                                "{}: hazır. {} klasör bağlandı.",
                                p.letter,
                                p.folders.len()
                            ));
                        }
                        Err(e) => {
                            if !e.chain().any(|c| {
                                c.is::<std::io::Error>() || c.is::<tokio::time::error::Elapsed>()
                            }) {
                                self.wanted.remove(&p.id);
                            }
                            self.w.info(&format!("{} • {e}", p.name));
                        }
                    }
                }
                Event::Stopped(id, m, res) => {
                    self.work.remove(&id);
                    if let Err(e) = res {
                        self.active.insert(id, m);
                        self.exiting = false;
                        self.w.info(&e.to_string());
                    } else {
                        self.w.info("Bağlantı kesildi.");
                    }
                }
                Event::Browse(p, res) => {
                    self.work.remove(&p.id);
                    if self.draft.id == p.id {
                        let list = res?.context("Klasör listesi alınamadı.")?;
                        self.draft = p.clone();
                        self.w.set(116, "");
                        self.auth();
                        if let Some(dir) = pick(self.w, p, list) {
                            self.w.set(120, &dir);
                            self.add(dir, self.w.get(121))?;
                        }
                        self.w
                            .info("Klasörleri aynı diskte bir araya getirebilirsin.");
                    }
                }
            }
        }
        if self.exiting && self.work.is_empty() && self.active.is_empty() {
            unsafe {
                EndDialog(self.w.0, 0);
            }
        }
        Ok(())
    }
    fn tick(&mut self) {
        if self.exiting {
            return;
        }
        self.active.retain(|_, m| m.running());
        for p in self.profiles.clone() {
            if self.wanted.contains(&p.id)
                && !self.active.contains_key(&p.id)
                && !self.work.contains(&p.id)
            {
                self.connect(p, false);
            }
        }
    }
    unsafe fn action(&mut self, id: i32, code: u32) -> Result<()> {
        let w = self.w;
        match id {
            101 => self.select(usize::MAX),
            102 if code == LBN_SELCHANGE => self.select(w.msg(102, LB_GETCURSEL, 0, 0) as usize),
            103 => {
                let k = startup()?;
                if w.checked(103) {
                    k.set_value(
                        "CuroFS",
                        &format!("\"{}\" --startup", std::env::current_exe()?.display()),
                    )?;
                } else {
                    let _ = k.delete_value("CuroFS");
                }
            }
            104 => {
                ensure!(self.work.is_empty(), "İşlem tamamlandığında tekrar dene.");
                self.exiting = true;
                if self.active.is_empty() {
                    EndDialog(w.0, 0);
                } else {
                    for id in self.active.keys().copied().collect::<Vec<_>>() {
                        self.disconnect(id);
                    }
                }
            }
            105 => {
                ensure!(
                    self.active
                        .get_mut(&self.draft.id)
                        .is_some_and(|m| m.running())
                        && occupied(self.draft.letter),
                    "Disk bağlı değil."
                );
                std::process::Command::new("explorer.exe")
                    .arg(format!("{}:\\", self.draft.letter))
                    .spawn()?;
            }
            115 if code == CBN_SELCHANGE => {
                w.set(116, "");
                self.draft.protected_secret.clear();
                self.auth();
            }
            117 => {
                let mut buf = vec![0u16; 32768];
                let title = wide("SSH özel anahtar dosyasını seç");
                let mut of = OPENFILENAMEW {
                    lStructSize: size_of::<OPENFILENAMEW>() as u32,
                    hwndOwner: w.0,
                    lpstrTitle: title.as_ptr(),
                    lpstrFile: buf.as_mut_ptr(),
                    nMaxFile: buf.len() as u32,
                    Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
                    ..Default::default()
                };
                if GetOpenFileNameW(&mut of) != 0 {
                    self.draft.key_file = String::from_utf16_lossy(
                        &buf[..buf.iter().position(|v| *v == 0).unwrap_or_default()],
                    );
                    self.draft.protected_secret.clear();
                    self.auth();
                    w.info("SSH özel anahtarı seçildi.");
                }
            }
            122 => self.add(w.get(120), w.get(121))?,
            124 => {
                let mut p = self.read()?;
                let (tx, h) = self.begin(p.id);
                let host = format!("{}:{}", p.host, p.port);
                w.info("Uzak klasörler alınıyor…");
                thread::spawn(move || {
                    let result = visit(&mut p, Some(String::new()), move |f| trust(h, &host, f));
                    let _ = tx.send(Event::Browse(p, result));
                    notify(h);
                });
            }
            125 => {
                let idx = w.msg(123, LB_GETCURSEL, 0, 0) as usize;
                if idx < self.draft.folders.len() {
                    self.draft.folders.remove(idx);
                    self.folders();
                }
            }
            130 => {
                if !w.get(120).trim().is_empty() {
                    self.add(w.get(120), w.get(121))?
                }
                let p = self.read()?;
                ensure!(
                    !self
                        .profiles
                        .iter()
                        .any(|q| q.id != p.id && q.letter == p.letter),
                    "Bu sürücü harfi başka bir sunucuya ayrılmış."
                );
                ensure!(!occupied(p.letter), "Sürücü harfi kullanımda.");
                if !p.folders.is_empty() {
                    p.validate(true)?
                }
                self.connect(p, true);
            }
            131 => self.disconnect(self.draft.id),
            132 => {
                if w.ask("Yerel bağlantı kaydı kaldırılsın mı? Sunucudaki dosyalara dokunulmaz.")
                {
                    let next: Vec<_> = self
                        .profiles
                        .iter()
                        .filter(|p| p.id != self.draft.id)
                        .cloned()
                        .collect();
                    save(&root(), &next)?;
                    self.wanted.remove(&self.draft.id);
                    self.profiles = next;
                    self.select(0);
                }
            }
            2 => {
                ShowWindow(w.0, SW_HIDE);
            }
            _ => {}
        }
        Ok(())
    }
}
fn trust(h: usize, host: &str, f: &str) -> bool {
    Win(h as HWND).ask(&format!("{host}\n\n{f}\n\nSunucunun SSH parmak izini güvenilir bir kaynaktan doğruladıysan bağlantıyı onayla."))
}
unsafe fn restore(h: HWND) {
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
}
pub unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == WM_INITDIALOG {
        return match App::new(Win(h)) {
            Ok(app) => {
                UI.with(|u| *u.borrow_mut() = Some(app));
                1
            }
            Err(e) => {
                MessageBoxW(
                    h,
                    wide(&e.to_string()).as_ptr(),
                    wide("CuroFS").as_ptr(),
                    MB_ICONERROR,
                );
                EndDialog(h, 1);
                1
            }
        };
    }
    if msg == WM_CLOSE {
        ShowWindow(h, SW_HIDE);
        return 1;
    }
    if msg == WM_COMMAND && (wp >> 16) as u32 == EN_CHANGE {
        return 0;
    }
    if msg == TRAY {
        if lp as u32 == WM_LBUTTONUP {
            restore(h);
        }
        if lp as u32 == WM_RBUTTONUP {
            let menu = CreatePopupMenu();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            AppendMenuW(menu, MF_STRING, 1000, wide("CuroFS'i aç").as_ptr());
            AppendMenuW(menu, MF_STRING, 104, wide("Çıkış").as_ptr());
            SetForegroundWindow(h);
            let sel = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            if sel == 1000 {
                restore(h);
            } else if sel == 104 {
                restore(h);
                PostMessageW(h, WM_COMMAND, 104, 0);
            }
        }
        return 1;
    }
    UI.with(|cell| {
        let Ok(mut state) = cell.try_borrow_mut() else {
            return 0;
        };
        let Some(app) = state.as_mut() else { return 0 };
        let w = app.w;
        match msg {
            WM_CTLCOLORDLG => return app.light as _,
            WM_CTLCOLORLISTBOX if GetDlgCtrlID(lp as HWND) == 102 => {
                SetBkColor(wp as _, 0x412910);
                SetTextColor(wp as _, 0xFFFFFF);
                return app.nav as _;
            }
            WM_CTLCOLORSTATIC => {
                let id = GetDlgCtrlID(lp as HWND);
                let dark = matches!(id, 301 | 302 | 303 | 103);
                SetBkMode(wp as _, TRANSPARENT as _);
                let color = match id {
                    301 => 0xC5E166,
                    302 | 303 | 103 => 0xFFFFFF,
                    308 => 0x635c0c,
                    _ => 0x412910,
                };
                SetTextColor(wp as _, color);
                return if dark { app.nav } else { app.light } as _;
            }
            WM_ERASEBKGND => {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                FillRect(wp as _, &r, app.light);
                let mut panel = RECT {
                    left: 0,
                    top: 0,
                    right: 126,
                    bottom: 358,
                };
                MapDialogRect(h, &mut panel);
                FillRect(wp as _, &panel, app.nav);
                return 1;
            }
            WM_DESTROY => {
                tray(w, NIM_DELETE);
                DeleteObject(app.font);
                DeleteObject(app.light);
                DeleteObject(app.nav);
                return 1;
            }
            WM_COMMAND => {
                if let Err(e) = app.action((wp & 65535) as i32, (wp >> 16) as u32) {
                    w.info(&e.to_string());
                }
            }
            DONE => {
                if let Err(e) = app.done() {
                    w.info(&e.to_string());
                }
            }
            WM_TIMER => app.tick(),
            _ => return 0,
        }
        app.buttons();
        for id in [304, 306, 308, 103] {
            InvalidateRect(GetDlgItem(h, id), null(), 1);
        }
        1
    })
}
struct Picker {
    profile: Profile,
    list: Listing,
    selected: Option<String>,
    loading: bool,
    rx: Option<Receiver<Result<Option<Listing>>>>,
}
fn pick(parent: Win, profile: Profile, list: Listing) -> Option<String> {
    PICK.with(|cell| {
        *cell.borrow_mut() = Some(Picker {
            profile,
            list,
            selected: None,
            loading: false,
            rx: None,
        })
    });
    unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            200usize as _,
            parent.0,
            Some(picker_proc),
            0,
        );
    }
    PICK.with(|cell| cell.borrow_mut().take().and_then(|p| p.selected))
}
unsafe extern "system" fn picker_proc(h: HWND, msg: u32, wp: usize, _: isize) -> isize {
    let w = Win(h);
    PICK.with(|cell| {
        let Ok(mut state) = cell.try_borrow_mut() else {
            return 0;
        };
        let Some(p) = state.as_mut() else { return 0 };
        let id = wp & 65535;
        if msg == WM_CLOSE || (msg == WM_COMMAND && id == 2) {
            EndDialog(h, 0);
            return 1;
        }
        if msg == WM_INITDIALOG || msg == DONE {
            if msg == DONE {
                let Some(Ok(res)) = p.rx.as_ref().map(|r| r.try_recv()) else {
                    return 0;
                };
                p.loading = false;
                w.enabled(1, true);
                w.enabled(201, true);
                match res {
                    Ok(Some(v)) => p.list = v,
                    _ => {
                        w.set(204, "Klasör açılamadı.");
                        return 1;
                    }
                }
            }
            w.set(202, &p.list.dir);
            w.msg(203, LB_RESETCONTENT, 0, 0);
            for dir in &p.list.children {
                w.add(203, dir)
            }
            w.set(204, "Açmak için klasöre çift tıkla.");
            return 1;
        }
        if msg != WM_COMMAND || p.loading {
            return 0;
        }
        if id == 1 {
            p.selected = Some(p.list.dir.clone());
            EndDialog(h, 1);
            return 1;
        }
        let dir = p.list.dir.trim_end_matches('/');
        let target = if id == 201 {
            format!("{dir}/..")
        } else if id == 203 && (wp >> 16) as u32 == LBN_DBLCLK {
            let Some(child) = p.list.children.get(w.msg(203, LB_GETCURSEL, 0, 0) as usize) else {
                return 0;
            };
            format!("{dir}/{child}")
        } else {
            return 0;
        };
        let (tx, rx) = channel();
        p.rx = Some(rx);
        p.loading = true;
        w.enabled(1, false);
        w.enabled(201, false);
        w.set(204, "Yükleniyor…");
        let mut profile = p.profile.clone();
        let hwnd = h as usize;
        thread::spawn(move || {
            let res = visit(&mut profile, Some(target), |_| false);
            let _ = tx.send(res);
            notify(hwnd);
        });
        1
    })
}
