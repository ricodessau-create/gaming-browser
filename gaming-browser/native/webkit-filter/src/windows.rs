#![allow(unsafe_code)]

//! WebView2: Anfragen vor dem Senden prüfen und gesperrte mit „403“ beantworten.

use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Environment,
};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_DOWNLOAD_STATE, COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS, ICoreWebView2_4,
    ICoreWebView2_8, ICoreWebView2DownloadOperation,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, BytesReceivedChangedEventHandler,
    CallDevToolsProtocolMethodCompletedHandler, DownloadStartingEventHandler,
    StateChangedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::core::{HSTRING, Interface, PWSTR};

use crate::{Request, RequestKind};

/// Stand eines laufenden Downloads.
pub struct Transfer {
    /// Eindeutig, solange der Download läuft.
    pub key: usize,
    pub url: String,
    pub received: u64,
    pub total: Option<u64>,
    /// `true`, sobald der Download beendet oder abgebrochen ist.
    pub over: bool,
    pub cancel: Box<dyn Fn()>,
}

/// Meldet den Fortschritt aller Downloads dieser Webview.
pub fn install_downloads(
    controller: &ICoreWebView2Controller,
    report: impl Fn(Transfer) + 'static,
) -> windows::core::Result<()> {
    let report = Rc::new(report);
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        // SAFETY: lebende COM-Objekte im UI-Thread mit gültigen Ausgabezeigern.
        unsafe {
            let operation = args.DownloadOperation()?;
            let progress = report.clone();
            let changed = BytesReceivedChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(operation) = sender {
                    progress(snapshot(&operation)?);
                }
                Ok(())
            }));
            let mut token = 0;
            operation.add_BytesReceivedChanged(&changed, &mut token)?;
            let finished = report.clone();
            let state = StateChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(operation) = sender {
                    finished(snapshot(&operation)?);
                }
                Ok(())
            }));
            operation.add_StateChanged(&state, &mut token)?;
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: Controller lebt; `token` ist ein gültiger Ausgabezeiger.
    unsafe {
        let core: ICoreWebView2_4 = controller.CoreWebView2()?.cast()?;
        core.add_DownloadStarting(&handler, &mut token)
    }
}

fn snapshot(operation: &ICoreWebView2DownloadOperation) -> windows::core::Result<Transfer> {
    let mut uri = PWSTR::null();
    let (mut received, mut total) = (0i64, 0i64);
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
    // SAFETY: lebendes COM-Objekt und gültige Ausgabezeiger; `take_pwstr` gibt den Text frei.
    unsafe {
        operation.Uri(&mut uri)?;
        operation.BytesReceived(&mut received)?;
        operation.TotalBytesToReceive(&mut total)?;
        operation.State(&mut state)?;
    }
    let handle = operation.clone();
    Ok(Transfer {
        key: operation.as_raw() as usize,
        url: take_pwstr(uri),
        received: u64::try_from(received).unwrap_or(0),
        total: u64::try_from(total).ok().filter(|total| *total > 0),
        over: state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
        cancel: Box::new(move || {
            // SAFETY: Aufruf im UI-Thread auf einem lebenden COM-Objekt.
            let _ = unsafe { handle.Cancel() };
        }),
    })
}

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

/// Schaltet den Ton dieser Webview stumm oder wieder an.
pub fn set_muted(controller: &ICoreWebView2Controller, muted: bool) -> windows::core::Result<()> {
    // SAFETY: lebendes COM-Objekt im UI-Thread.
    unsafe {
        let core: ICoreWebView2_8 = controller.CoreWebView2()?.cast()?;
        core.SetIsMuted(muted)
    }
}

/// Gibt die Seite gerade Ton aus? Zählt auch, wenn der Tab stumm geschaltet ist.
pub fn is_playing_audio(controller: &ICoreWebView2Controller) -> windows::core::Result<bool> {
    let mut playing = windows::core::BOOL::default();
    // SAFETY: lebendes COM-Objekt im UI-Thread mit gültigem Ausgabezeiger.
    unsafe {
        let core: ICoreWebView2_8 = controller.CoreWebView2()?.cast()?;
        core.IsDocumentPlayingAudio(&mut playing)?;
    }
    Ok(playing.as_bool())
}

/// Sperrt Drittanbieter-Cookies für diese Webview über das DevTools-Protokoll. `done` meldet,
/// ob WebView2 den Befehl angenommen hat; erst danach sollte die Seite geladen werden.
pub fn block_third_party_cookies(
    controller: &ICoreWebView2Controller,
    done: impl FnOnce(windows::core::Result<()>) + 'static,
) -> windows::core::Result<()> {
    // SAFETY: lebendes COM-Objekt im UI-Thread.
    let core = unsafe { controller.CoreWebView2()? };
    // Ohne `Network.enable` bleibt die Sperre wirkungslos. Puffer aus: nichts mitschneiden.
    call_devtools(
        &core,
        "Network.enable",
        r#"{"maxTotalBufferSize":0,"maxResourceBufferSize":0,"maxPostDataSize":0}"#,
        |_| {},
    )?;
    call_devtools(
        &core,
        "Network.setCookieControls",
        r#"{"enableThirdPartyCookieRestriction":true,"disableThirdPartyCookieMetadata":true,"disableThirdPartyCookieHeuristics":true}"#,
        done,
    )
}

/// Bremst diese Webview: `cpu_percent` drosselt das Ausführen der Seite, `mbit` die
/// Bandbreite ihrer Anfragen. `None` hebt die jeweilige Bremse auf.
pub fn set_limits(
    controller: &ICoreWebView2Controller,
    cpu_percent: Option<u8>,
    mbit: Option<u32>,
) -> windows::core::Result<()> {
    // SAFETY: lebendes COM-Objekt im UI-Thread.
    let core = unsafe { controller.CoreWebView2()? };
    let report = |result: windows::core::Result<()>| {
        if let Err(error) = result {
            eprintln!("Limiter nicht angenommen: {error}");
        }
    };
    let rate = cpu_percent.map_or(1.0, |percent| 100.0 / f64::from(percent.max(1)));
    call_devtools(
        &core,
        "Emulation.setCPUThrottlingRate",
        &format!(r#"{{"rate":{rate:.3}}}"#),
        report,
    )?;
    call_devtools(
        &core,
        "Network.enable",
        r#"{"maxTotalBufferSize":0,"maxResourceBufferSize":0,"maxPostDataSize":0}"#,
        report,
    )?;
    // -1 = unbegrenzt.
    let bytes = mbit.map_or(-1, |mbit| i64::from(mbit) * 125_000);
    call_devtools(
        &core,
        "Network.emulateNetworkConditions",
        &format!(
            r#"{{"offline":false,"latency":0,"downloadThroughput":{bytes},"uploadThroughput":{bytes}}}"#
        ),
        report,
    )
}

/// Liefert die Messwerte der Seite (`Performance.getMetrics`) als JSON.
pub fn page_metrics(
    controller: &ICoreWebView2Controller,
    done: impl FnOnce(String) + 'static,
) -> windows::core::Result<()> {
    // SAFETY: lebendes COM-Objekt im UI-Thread.
    let core = unsafe { controller.CoreWebView2()? };
    call_devtools(&core, "Performance.enable", "{}", |_| {})?;
    call_devtools_json(&core, "Performance.getMetrics", "{}", move |result| {
        if let Ok(json) = result {
            done(json);
        }
    })
}

/// Leert den HTTP-Zwischenspeicher des Profils; Cookies und Anmeldungen bleiben.
pub fn clear_cache(controller: &ICoreWebView2Controller) -> windows::core::Result<()> {
    // SAFETY: lebendes COM-Objekt im UI-Thread.
    let core = unsafe { controller.CoreWebView2()? };
    call_devtools(&core, "Network.clearBrowserCache", "{}", |result| {
        if let Err(error) = result {
            eprintln!("Zwischenspeicher nicht geleert: {error}");
        }
    })
}

fn call_devtools(
    core: &ICoreWebView2,
    method: &str,
    parameters: &str,
    done: impl FnOnce(windows::core::Result<()>) + 'static,
) -> windows::core::Result<()> {
    call_devtools_json(core, method, parameters, move |result| {
        done(result.map(drop))
    })
}

fn call_devtools_json(
    core: &ICoreWebView2,
    method: &str,
    parameters: &str,
    done: impl FnOnce(windows::core::Result<String>) + 'static,
) -> windows::core::Result<()> {
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
            done(result.map(|()| json));
            Ok(())
        }));
    // SAFETY: lebendes COM-Objekt im UI-Thread; die Texte leben bis zum Ende des Aufrufs.
    unsafe {
        core.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(parameters),
            &handler,
        )
    }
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
