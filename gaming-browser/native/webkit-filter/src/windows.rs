#![allow(unsafe_code)]

//! WebView2: Anfragen vor dem Senden prüfen und gesperrte mit „403“ beantworten.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
    ICoreWebView2Controller, ICoreWebView2Environment,
};
use webview2_com::{WebResourceRequestedEventHandler, take_pwstr};
use windows::core::{HSTRING, PWSTR};

use crate::{Request, RequestKind};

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
