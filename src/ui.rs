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
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
};

use super::view::View;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;
const OPEN: u32 = WM_APP + 12;
const TRAY: u32 = WM_APP + 10;
const DONE: u32 = WM_APP + 11;
thread_local! {static UI:RefCell<Option<App>>=const{RefCell::new(None)};}
#[derive(Clone, Copy)]
struct Win(HWND);
impl Win {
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
}
pub fn notify(h: usize) {
    unsafe {
        PostMessageW(h as HWND, DONE, 0, 0);
    }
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

pub enum Event {
    Input(Value),
    Checked(Profile, bool, Result<Option<Listing>>),
    Started(Uuid, Result<Mount>),
    Stopped(Uuid, Mount, bool, Result<()>),
    Health(Uuid, bool),
}
struct App {
    w: Win,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    view: Option<View>,
    list: Vec<Profile>,
    draft: Option<Profile>,
    verified: Option<Uuid>,
    review: Review,
    busy: HashSet<Uuid>,
    active: HashMap<Uuid, Mount>,
    errors: HashMap<Uuid, String>,
    retry: HashMap<Uuid, Instant>,
    checking: HashSet<Uuid>,
    offline: HashSet<Uuid>,
    submitting: Option<Uuid>,
    exiting: bool,
    next_health: Instant,
}
impl App {
    fn new(w: Win) -> Result<Self> {
        let (tx, rx) = channel();
        Ok(Self {
            w,
            tx,
            rx,
            view: None,
            list: load(&root())?,
            draft: None,
            verified: None,
            review: Review::default(),
            busy: HashSet::new(),
            active: HashMap::new(),
            errors: HashMap::new(),
            retry: HashMap::new(),
            checking: HashSet::new(),
            offline: HashSet::new(),
            submitting: None,
            exiting: false,
            next_health: Instant::now() + Duration::from_secs(30),
        })
    }
    fn send(&self, d: Value) {
        if let Some(v) = &self.view {
            v.send(d)
        }
    }
    fn state(&self) {
        if self.view.is_none() {
            return;
        }
        let rows:Vec<_>=self.list.iter().map(|p|{
 let id=p.id;
 json!({"id":id,"name":p.name,"host":p.host,"port":p.port,"user":p.username,"key":p.key_file,
 "folders":p.folders,"letter":p.letter,"ro":p.read_only,"auto":p.auto_mount,"active":self.active.contains_key(&id),"busy":self.busy.contains(&id),"offline":self.offline.contains(&id),"error":self.errors.get(&id),"retry":self.retry.contains_key(&id)})
 }).collect();
        let free: String = "VWXYUTSRQPONMLKJIHGFEDZ"
            .chars()
            .filter(|l| !occupied(*l) && !self.list.iter().any(|p| p.letter == *l))
            .collect();
        self.send(json!({"type":"state","rows":rows,"free":free,"exiting":self.exiting}));
    }
    fn work(&self, f: impl FnOnce() -> Event + Send + 'static) {
        let tx = self.tx.clone();
        let h = self.w.0 as usize;
        thread::spawn(move || {
            let _ = tx.send(f());
            notify(h);
        });
    }
    fn read(&self, data: &mut Value) -> Result<Profile> {
        let secret = Zeroizing::new(match data["password"].take() {
            Value::String(s) => s,
            _ => String::new(),
        });
        let field = |k: &str| data[k].as_str().unwrap_or("").trim();
        let orig = self
            .draft
            .as_ref()
            .context("Bağlantı ekranını yeniden aç.")?;
        let mut p = orig.clone();
        let (host, user, port) = endpoint(
            field("host"),
            field("user"),
            field("port").parse().context("Portu kontrol et.")?,
        )?;
        let key = field("key");
        if p.host != host || p.port != port {
            p.host_key.clear();
            p.algorithm.clear();
            p.protected_secret.clear();
        }
        if p.username != user || p.key_file != key {
            p.protected_secret.clear()
        }
        p.host = host;
        p.username = user;
        p.port = port;
        p.key_file = key.to_owned();
        if !secret.is_empty() {
            p.protected_secret = protect(&secret)?;
        }
        p.validate(false)?;
        Ok(p)
    }
    fn check_letter(&self, p: &Profile) -> Result<()> {
        ensure!(
            !occupied(p.letter)
                && !self
                    .list
                    .iter()
                    .any(|x| x.id != p.id && x.letter == p.letter),
            "Harf artık kullanımda. Geri dönüp başka bir harf seç."
        );
        Ok(())
    }
    fn check(&mut self, mut p: Profile, manual: bool, path: Option<String>) {
        let h = self.w.0 as usize;
        let host = format!("{}:{}", p.host, p.port);
        self.busy.insert(p.id);
        self.retry.remove(&p.id);
        self.errors.remove(&p.id);
        if manual {
            self.submitting = Some(p.id)
        }
        self.work(move || {
            let result = visit(&mut p, path, move |f| manual && trust(h, &host, f));
            Event::Checked(p, manual, result)
        });
    }
    fn pause(&mut self, id: Uuid) -> Result<()> {
        let mut p = self
            .list
            .iter()
            .find(|p| p.id == id)
            .context("Disk bulunamadı.")?
            .clone();
        p.auto_mount = false;
        persist(&root(), &mut self.list, p)?;
        self.retry.remove(&id);
        self.errors.remove(&id);
        self.offline.remove(&id);
        Ok(())
    }
    fn stop(&mut self, id: Uuid, pause: bool) -> Result<()> {
        if let Some(mut m) = self.active.remove(&id) {
            self.busy.insert(id);
            self.work(move || {
                let r = m.stop();
                Event::Stopped(id, m, pause, r)
            });
        } else if pause {
            self.pause(id)?;
        }
        Ok(())
    }
    fn input(&mut self, mut d: Value) -> Result<()> {
        let action = d["action"].as_str().unwrap_or("").to_owned();
        ensure!(!self.exiting, "Uygulama kapanıyor.");
        if action != "confirm" {
            self.review.clear();
        }
        if matches!(
            action.as_str(),
            "new" | "cancel" | "edit" | "reuse" | "back"
        ) {
            self.verified = None;
        }
        match action.as_str() {
            "back" | "revise" => {}
            "ready" => {
                self.state();
                self.send(json!({"type":"ready"}));
            }
            "new" => {
                self.draft = Some(Profile::default());
            }
            "cancel" => {
                if self.submitting.is_none() {
                    self.draft = None;
                }
            }
            "key" => unsafe {
                let mut buf = vec![0u16; 32768];
                let title = wide("SSH özel anahtarını seç");
                let mut of = OPENFILENAMEW {
                    lStructSize: size_of::<OPENFILENAMEW>() as _,
                    hwndOwner: self.w.0,
                    lpstrTitle: title.as_ptr(),
                    lpstrFile: buf.as_mut_ptr(),
                    nMaxFile: buf.len() as _,
                    Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
                    ..Default::default()
                };
                if GetOpenFileNameW(&mut of) != 0 {
                    self.send(json!({"type":"key","path":String::from_utf16_lossy(&buf[..buf.iter().position(|v|*v==0).unwrap_or_default()])}));
                }
            },
            "browse" => {
                ensure!(self.submitting.is_none(), "Bağlantı sürüyor.");
                let p = self.read(&mut d)?;
                ensure!(
                    !self.busy.contains(&p.id) && !self.active.contains_key(&p.id),
                    "Önce diski ayır."
                );
                let path = remote_path(d["path"].as_str().unwrap_or(""));
                self.check(p, true, Some(path));
            }
            "review" => {
                ensure!(self.submitting.is_none(), "Bağlantı sürüyor.");
                let p = self.draft.as_ref().context("Bağlantıyı yeniden aç.")?;
                ensure!(self.verified == Some(p.id), "Önce sunucuya bağlan.");
                let token = self.review.prepare(
                    p,
                    d["letter"].as_str().unwrap_or(""),
                    d["name"].as_str().unwrap_or(""),
                    d["ro"] == true,
                    serde_json::from_value(d["folders"].clone())?,
                )?;
                let chosen = self.review.snapshot()?;
                self.check_letter(chosen)?;
                self.send(json!({"type":"review","token":token,"host":chosen.host,"port":chosen.port,"user":chosen.username,"letter":chosen.letter,"name":chosen.name,"folders":chosen.folders,"ro":chosen.read_only}));
            }
            "confirm" => {
                let p = self
                    .review
                    .confirm(Uuid::parse_str(d["token"].as_str().unwrap_or(""))?)?;
                ensure!(
                    self.verified == Some(p.id)
                        && self.submitting.is_none()
                        && !self.busy.contains(&p.id)
                        && !self.active.contains_key(&p.id),
                    "Seçimi yeniden kontrol et."
                );
                self.check_letter(&p)?;
                self.check(p, true, None);
            }
            "exit" => {
                ensure!(self.busy.is_empty(), "İşlem tamamlanınca tekrar dene.");
                let prompt = "Çıkınca bağlı diskler ayrılır. Uygulamayı açtığında bu diskler geri gelir.\n\nÇıkılsın mı?";
                if self.active.is_empty() || self.w.ask(prompt) {
                    self.exiting = true;
                    for id in self.active.keys().copied().collect::<Vec<_>>() {
                        self.stop(id, false)?;
                    }
                }
            }
            _ => {
                let id = Uuid::parse_str(d["id"].as_str().unwrap_or(""))?;
                let p = self
                    .list
                    .iter()
                    .find(|p| p.id == id)
                    .context("Disk bulunamadı.")?
                    .clone();
                ensure!(!self.busy.contains(&id), "Bu disk için işlem sürüyor.");
                match action.as_str() {
                    "open" => {
                        ensure!(
                            self.active.get_mut(&id).is_some_and(|m| m.running())
                                && occupied(p.letter),
                            "Disk kullanılamıyor."
                        );
                        std::process::Command::new("explorer.exe")
                            .arg(format!("{}:\\", p.letter))
                            .spawn()?;
                    }
                    "pause" => self.stop(id, true)?,
                    "reuse" => {
                        let mut draft = p;
                        draft.id = Uuid::new_v4();
                        draft.folders.clear();
                        self.draft = Some(draft);
                        self.send(json!({"type":"reuse", "id":id}));
                    }
                    _ => {
                        ensure!(!self.active.contains_key(&id), "Önce diski ayır.");
                        match action.as_str() {
                            "edit" => {
                                self.draft = Some(p);
                                self.send(json!({"type":"edit","id":id}));
                            }
                            "connect" => {
                                ensure!(self.submitting.is_none(), "Bağlantı sürüyor.");
                                let mut p = p;
                                p.auto_mount = true;
                                self.check(p, true, None);
                            }
                            "forget" => {
                                let question = format!(
                                    "{} kaydı ve kayıtlı parolası bu bilgisayardan kaldırılsın mı?\n\nUzak dosyalar korunur.",
                                    p.name
                                );
                                if self.w.ask(&question) {
                                    let mut next = self.list.clone();
                                    next.retain(|p| p.id != id);
                                    save(&root(), &next)?;
                                    self.list = next;
                                    self.retry.remove(&id);
                                    self.errors.remove(&id);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn failure(&mut self, id: Uuid, e: anyhow::Error) {
        self.busy.remove(&id);
        let message = e.to_string();
        if self.submitting == Some(id) {
            self.submitting = None;
            self.send(json!({"type":"error","message":message}));
        }
        if self.list.iter().any(|p| p.id == id && p.auto_mount) {
            if message.starts_with("SSH bağlantısı")
                || message.starts_with("SFTP zaman")
                || message.starts_with("Disk bağlanamadı")
            {
                self.retry
                    .insert(id, Instant::now() + Duration::from_secs(60));
            }
            self.errors.insert(id, message);
        }
    }
    fn done(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Input(data) => self.input(data)?,
            Event::Checked(p, manual, result) => {
                let id = p.id;
                match result {
                    Err(e) => self.failure(id, e),
                    Ok(Some(l)) => {
                        self.busy.remove(&id);
                        self.submitting = None;
                        self.verified = Some(p.id);
                        self.draft = Some(p);
                        self.send(json!({"type":"listing","path":l.dir,"children":l.children}));
                    }
                    Ok(None) => {
                        if manual && let Err(e) = persist(&root(), &mut self.list, p.clone()) {
                            self.failure(id, e);
                            return Ok(());
                        }
                        if manual {
                            self.submitting = None;
                            self.draft = None;
                            self.verified = None;
                            self.send(json!({"type":"saved"}));
                        }
                        self.work(move || Event::Started(id, Mount::start(&p, &tool(), &root())));
                    }
                }
            }
            Event::Started(id, result) => {
                self.busy.remove(&id);
                match result {
                    Ok(m) => {
                        self.active.insert(id, m);
                        self.offline.remove(&id);
                        self.errors.remove(&id);
                    }
                    Err(e) => self.failure(id, e),
                }
            }
            Event::Stopped(id, m, pause, result) => {
                self.busy.remove(&id);
                if let Err(e) = result {
                    self.active.insert(id, m);
                    self.exiting = false;
                    return Err(e);
                }
                self.offline.remove(&id);
                if pause {
                    self.pause(id)?;
                }
            }
            Event::Health(id, ok) => {
                self.checking.remove(&id);
                if self.active.contains_key(&id) {
                    if ok {
                        self.offline.remove(&id);
                    } else {
                        self.offline.insert(id);
                    }
                }
            }
        }
        Ok(())
    }
    fn tick(&mut self) {
        if self.exiting {
            return;
        }
        let health = Instant::now() >= self.next_health;
        if health {
            self.next_health = Instant::now() + Duration::from_secs(30);
        }
        for p in self.list.clone() {
            let id = p.id;
            if self.busy.contains(&id) || !p.auto_mount {
                continue;
            }
            if let Some(m) = self.active.get_mut(&id) {
                if m.running() {
                    if health && self.checking.insert(id) {
                        let probe = m.monitor.clone();
                        self.work(move || Event::Health(id, probe.healthy(&p)));
                    }
                    continue;
                }
                self.active.remove(&id);
                self.offline.remove(&id);
                self.retry
                    .insert(id, Instant::now() + Duration::from_secs(5));
                self.errors.insert(id, "Disk bağlantısı kesildi.".into());
            }
            if self.draft.as_ref().is_some_and(|x| x.id == id) {
                continue;
            }
            if self
                .retry
                .get(&id)
                .map_or(!self.errors.contains_key(&id), |t| Instant::now() >= *t)
            {
                self.check(p, false, None)
            }
        }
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
        SetWindowTextW(h, wide("CuroFS").as_ptr());
        match App::new(Win(h)) {
            Ok(mut a) => {
                tray(Win(h), NIM_ADD);
                a.tick();
                UI.with(|u| *u.borrow_mut() = Some(a));
                SetTimer(h, 1, 3000, None);
                if std::env::args().nth(1).as_deref() == Some("--startup") {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                } else {
                    PostMessageW(h, OPEN, 0, 0);
                }
            }
            Err(e) => {
                MessageBoxW(
                    h,
                    wide(&e.to_string()).as_ptr(),
                    wide("CuroFS").as_ptr(),
                    MB_ICONERROR,
                );
                EndDialog(h, 1);
            }
        }
        return 1;
    }
    if msg == WM_GETMINMAXINFO {
        let limits = &mut *(lp as *mut MINMAXINFO);
        limits.ptMinTrackSize = POINT { x: 480, y: 460 };
        return 1;
    }
    if msg == WM_CLOSE {
        ShowWindow(h, SW_HIDE);
        return 1;
    }
    if msg == WM_SHOWWINDOW && wp != 0 {
        PostMessageW(h, OPEN, 0, 0);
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
                PostMessageW(h, WM_COMMAND, 104, 0);
            }
        }
        return 1;
    }
    if !matches!(
        msg,
        OPEN | DONE | WM_SIZE | WM_TIMER | WM_COMMAND | WM_DESTROY
    ) {
        return 0;
    }
    UI.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return 0;
        };
        if msg == WM_DESTROY {
            tray(Win(h), NIM_DELETE);
            slot.take();
            return 0;
        }
        let Some(a) = slot.as_mut() else { return 0 };
        match msg {
            OPEN if a.view.is_none() && IsWindowVisible(h) != 0 => {
                match View::create(h as usize, a.tx.clone()) {
                    Ok(v) => a.view = Some(v),
                    Err(e) => {
                        MessageBoxW(
                            h,
                            wide(&format!(
                                "Arayüz açılamadı. WebView2 kurulumunu kontrol et.\n{e}"
                            ))
                            .as_ptr(),
                            wide("CuroFS").as_ptr(),
                            MB_ICONERROR,
                        );
                    }
                }
            }
            WM_SIZE => {
                if let Some(v) = &a.view {
                    v.resize(h as usize)
                }
                return 0;
            }
            WM_COMMAND if wp == 104 => {
                if let Err(e) = a.input(json!({"action":"exit"})) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("CuroFS").as_ptr(),
                        MB_ICONINFORMATION,
                    );
                }
            }
            WM_COMMAND if wp == 2 => {
                ShowWindow(h, SW_HIDE);
            }
            WM_TIMER | DONE => {
                while let Ok(event) = a.rx.try_recv() {
                    if let Err(e) = a.done(event) {
                        if IsWindowVisible(h) == 0 {
                            restore(h)
                        }
                        a.send(json!({"type":"error","message":e.to_string()}))
                    }
                }
                if msg == WM_TIMER {
                    a.tick()
                }
            }
            _ => return 0,
        }
        a.state();
        if a.exiting && a.active.is_empty() && a.busy.is_empty() {
            tray(Win(h), NIM_DELETE);
            slot.take();
            EndDialog(h, 0);
        }
        1
    })
}
