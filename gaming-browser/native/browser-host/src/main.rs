#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod ipc;

use cef::*;

/// Release builds are blocked until the Windows CEF sandbox bootstrap is
/// integrated. This compile_error! is intentional and required by
/// CEF_INTEGRATION.md: the dev executable sets `no_sandbox = 1` which is
/// unsafe for distribution. The sandbox bootstrap needs to:
///
/// 1. Acquire the CEF sandbox helper binary (`chrome-sandbox` /
///    `cef_sandbox.lib`) and link it.
/// 2. Replace the `no_sandbox: 1` setting with the real sandbox init path
///    (`sandbox_info` / `SandboxInfo::new()`).
/// 3. Use a dedicated subprocess entry point so helper processes inherit
///    the sandbox correctly.
/// 4. Verify sandbox behavior in packaged builds on a clean Windows install.
///
/// See `gaming-browser/docs/CEF_INTEGRATION.md` for the full checklist.
#[cfg(not(debug_assertions))]
compile_error!("Release builds are blocked until the Windows CEF sandbox bootstrap is integrated.");

wrap_client! {
    struct AndromedaClient;
    impl Client {}
}

wrap_app! {
    struct AndromedaApp;

    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(AndromedaBrowserProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct AndromedaBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);

            let command_line = command_line_get_global()
                .expect("CEF did not provide the global command line");
            let requested_url = CefString::from(
                &command_line.switch_value(Some(&CefString::from("url"))),
            )
            .to_string();
            let requested_url = if requested_url.is_empty() {
                "https://www.example.com/".to_string()
            } else {
                requested_url
            };
            let url = CefString::from(requested_url.as_str());

            let window_info = WindowInfo {
                runtime_style: RuntimeStyle::ALLOY,
                ..Default::default()
            };

            #[cfg(target_os = "windows")]
            let window_info = window_info.set_as_popup(Default::default(), "Andromeda Browser");

            let settings = BrowserSettings::default();
            let mut client = AndromedaClient::new();
            let created = browser_host_create_browser(
                Some(&window_info),
                Some(&mut client),
                Some(&url),
                Some(&settings),
                None,
                None,
            );

            if created == 0 {
                eprintln!("CEF rejected the initial browser creation request.");
                quit_message_loop();
            }
        }
    }
}

fn main() {
    let args = cef::args::Args::new();
    let main_args = args.as_main_args();
    let Some(command_line) = args.as_cmd_line() else {
        eprintln!("Could not parse the native process command line.");
        std::process::exit(2);
    };

    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let process_exit_code = execute_process(Some(main_args), None, std::ptr::null_mut());
    if process_exit_code >= 0 {
        std::process::exit(process_exit_code);
    }

    let mut app = AndromedaApp::new();
    let settings = Settings {
        // Development-only mode. Release builds are compile-blocked until sandbox bootstrap exists.
        no_sandbox: 1,
        ..Default::default()
    };

    if initialize(
        Some(main_args),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) == 0
    {
        eprintln!("CEF initialization failed.");
        std::process::exit(3);
    }

    let _ = command_line;
    run_message_loop();
    shutdown();
}
