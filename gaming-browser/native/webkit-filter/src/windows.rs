#![allow(unsafe_code)]

//! WebView2: Anfragen vor dem Senden prüfen und gesperrte mit „403“ beantworten.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, ICoreWebView2Controller, ICoreWebView2Environment,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::core::{HSTRING, PWSTR};

use crate::{Request, RequestKind};

/// Meldet Tastendrücke (Strg, Umschalt, Alt, Taste). `true` = verarbeitet, die Seite bekommt
/// sie dann nicht mehr.
pub fn install_keys(
    controller: &ICoreWebView2Controller,
    handle: impl Fn(bool, bool, bool, &str) -> bool + 'static,
) -> windows::core::Result<()> {
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        // SAFETY: lebendes COM-Objekt im UI-Thread mit gültigen Ausgabezeigern.
        unsafe {
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut code = 0u32;
            args.VirtualKey(&mut code)?;
            let Some(key) = key_name(code) else {
                return Ok(());
            };
            let down = |vk: u16| GetKeyState(i32::from(vk)) < 0;
            if handle(down(VK_CONTROL.0), down(VK_SHIFT.0), down(VK_MENU.0), &key) {
                args.SetHandled(true)?;
            }
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: Controller lebt; `token` ist ein gültiger Ausgabezeiger.
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }
}

/// Windows-Tastencode → Name wie in der Kürzeltabelle.
fn key_name(code: u32) -> Option<String> {
    Some(match code {
        0x09 => "tab".into(),
        0x25 => "left".into(),
        0x27 => "right".into(),
        0x73 => "f4".into(),
        0x74 => "f5".into(),
        0x30 | 0x60 => "0".into(),
        0x6B | 0xBB => "+".into(),
        0x6D | 0xBD => "-".into(),
        0x41..=0x5A => char::from_u32(code)?.to_ascii_lowercase().to_string(),
        _ => return None,
    })
}

/// Hängt den Filter an die Webview. `block` wird im Hauptthread für jede Anfrage gefragt.
pub fn install(
    controller: &ICoreWebView2Controller,
    environment: &ICoreWebView2Environment,
    block: impl Fn(&Request) -> bool + 'static,
) -> windows::core::Result<()> {
    let environment = environment.clone();
    // SAFETY: Aufrufe an lebende COM-Objekte im UI-Thread; alle Ausgabezeiger sind gültig,
    // und von WebView2 gelieferte Zeichenketten gibt `take_pwstr` frei.
    unsafe {
        let view = controller.CoreWebView2()?;
        view.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            let (Some(sender), Some(args)) = (sender, args) else {
                return Ok(());
            };
            let mut url = PWSTR::null();
            args.Request()?.Uri(&mut url)?;
            let mut page = PWSTR::null();
            sender.Source(&mut page)?;
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut context)?;
            let request = Request {
                url: take_pwstr(url),
                page: take_pwstr(page),
                kind: match context {
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => RequestKind::Image,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => RequestKind::Script,
                    _ => RequestKind::Other,
                },
            };
            if block(&request) {
                let response = environment.CreateWebResourceResponse(
                    None,
                    403,
                    &HSTRING::from("Blocked"),
                    &HSTRING::new(),
                )?;
                args.SetResponse(&response)?;
            }
            Ok(())
        }));
        let mut token = 0;
        view.add_WebResourceRequested(&handler, &mut token)?;
    }
    Ok(())
}
