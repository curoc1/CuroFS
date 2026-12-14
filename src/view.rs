//! Local, embedded UI. No HTTP listener, WebView host objects or remote documents.
#![allow(unsafe_op_in_unsafe_fn)]
use super::ui::{Event, notify};
use curofs::{profiles::root, wide};
use std::sync::mpsc::{Sender, channel};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::Win32::Foundation::{HWND, RECT};
use windows_core::{Interface, PCWSTR, PWSTR};

pub struct View(ICoreWebView2Controller, ICoreWebView2);
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Close();
        }
    }
}
impl View {
    pub unsafe fn create(h: usize, tx: Sender<Event>) -> anyhow::Result<Self> {
        let dir = wide(&root().join("Interface").to_string_lossy());
        let (a, b) = channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    PCWSTR(dir.as_ptr()),
                    None,
                    &handler,
                )
                .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |code, o| {
                code?;
                let _ = a.send(o);
                Ok(())
            }),
        )?;
        let env = b.recv()?.ok_or_else(|| anyhow::anyhow!("WebView2"))?;
        let (a, b) = channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                env.CreateCoreWebView2Controller(HWND(h as _), &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |code, o| {
                code?;
                let _ = a.send(o);
                Ok(())
            }),
        )?;
        let controller = b.recv()?.ok_or_else(|| anyhow::anyhow!("WebView2"))?;
        let view = controller.CoreWebView2()?;
        let settings = view.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        if let Ok(opt) = settings.cast::<ICoreWebView2Settings3>() {
            opt.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(opt) = settings.cast::<ICoreWebView2Settings4>() {
            opt.SetIsPasswordAutosaveEnabled(false)?;
            opt.SetIsGeneralAutofillEnabled(false)?;
        }
        let mut t = 0;
        // NavigateToString reports a data URI on some runtimes. Allow this one
        // programmatic load only. The resulting document must be about:blank.
        let first = std::cell::Cell::new(true);
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut s = PWSTR::null();
                    args.Uri(&mut s)?;
                    let uri = CoTaskMemPWSTR::from(s).to_string();
                    let mut user = windows_core::BOOL::default();
                    args.IsUserInitiated(&mut user)?;
                    if !first.replace(false)
                        || user.as_bool()
                        || !(uri.starts_with("data:text/html") || uri == "about:blank")
                    {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut t,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut s = PWSTR::null();
                    args.Source(&mut s)?;
                    if CoTaskMemPWSTR::from(s).to_string() != "about:blank" {
                        return Ok(());
                    }
                    args.WebMessageAsJson(&mut s)?;
                    let msg = zeroize::Zeroizing::new(CoTaskMemPWSTR::from(s).to_string());
                    if let Ok(data) = serde_json::from_str(&msg) {
                        let _ = tx.send(Event::Input(data));
                        notify(h);
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        let v = Self(controller, view);
        v.resize(h);
        v.0.SetIsVisible(true)?;
        let html = include_str!("index.html")
            .replace("/*theme*/", include_str!("style.css"))
            .replace("/*code*/", include_str!("app.js"));
        v.1.NavigateToString(PCWSTR(wide(&html).as_ptr()))?;
        Ok(v)
    }
    pub fn resize(&self, h: usize) {
        unsafe {
            let mut r = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(HWND(h as _), &mut r);
            let _ = self.0.SetBounds(r);
        }
    }
    pub fn send(&self, data: serde_json::Value) {
        unsafe {
            let _ = self
                .1
                .PostWebMessageAsJson(PCWSTR(wide(&data.to_string()).as_ptr()));
        }
    }
}
