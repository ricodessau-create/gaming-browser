#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use cef::*;

mod ipc;

static IPC_BOOTSTRAP: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();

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
            // The native shell should open the actual Andromeda UI during
            // development, not an unrelated example page. An explicit CEF
            // --url switch takes precedence; ANDROMEDA_UI_URL is useful for
            // packaged builds and automated smoke tests.
            let mut requested_url = if !requested_url.is_empty() {
                requested_url
            } else if let Ok(configured_url) = std::env::var("ANDROMEDA_UI_URL") {
                configured_url
            } else {
                "http://127.0.0.1:5173/".to_string()
            };
            // Only attach the one-process IPC credential to the local UI.
            // Never leak it to arbitrary websites passed through --url.
            let is_local_ui = if requested_url.starts_with("file://") {
                true
            } else {
                let authority = requested_url
                    .strip_prefix("http://")
                    .map(|rest| rest.split(|character| matches!(character, '/' | '?' | '#')).next().unwrap_or(""));
                let host_port = authority.map(|value| value.rsplit('@').next().unwrap_or(""));
                matches!(host_port, Some("localhost" | "127.0.0.1"))
                    || host_port.is_some_and(|value| {
                        value.starts_with("localhost:") || value.starts_with("127.0.0.1:")
                    })
            };
            if is_local_ui {
                if let Some((endpoint, token)) = IPC_BOOTSTRAP.get() {
                    let separator = if requested_url.contains('?') { '&' } else { '?' };
                    requested_url.push(separator);
                    requested_url.push_str("andromeda_ipc=");
                    requested_url.push_str(endpoint);
                    requested_url.push_str("&andromeda_token=");
                    requested_url.push_str(token);
                }
            }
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

    let ipc_server = ipc::IpcServer::start().expect("Could not start the local IPC server");
    let _ = IPC_BOOTSTRAP.set((ipc_server.endpoint.clone(), ipc_server.token.clone()));
    let ipc_state = ipc_server.state.clone();
    let ipc_events = ipc_server.event_sender();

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

    // Run real OS process detection off the CEF UI thread. The scanner keeps
    // its sysinfo cache between polls; it does not change Game Mode yet because
    // the versioned UI IPC transport is not connected at this stage.
    let stop_detection = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_stop = std::sync::Arc::clone(&stop_detection);
    let detection_state = ipc_state.clone();
    let detection_events = ipc_events.clone();
    let detection_worker = std::thread::Builder::new()
        .name("andromeda-game-detection".into())
        .spawn(move || {
            let mut scanner = game_engine::GameProcessScanner::new();
            let mut previous_game: Option<String> = None;

            while !worker_stop.load(std::sync::atomic::Ordering::Relaxed) {
                let current_game = scanner.detect_known_game().matched_profile_id;
                if current_game != previous_game {
                    match &current_game {
                        Some(game_id) => eprintln!("[Andromeda] Game detected: {game_id}"),
                        None if previous_game.is_some() => {
                            eprintln!("[Andromeda] Previously detected game has exited")
                        }
                        None => {}
                    }
                    let _ = detection_events.send(ipc_contract::HostEvent::GameDetection {
                        game_id: current_game.clone(),
                    });
                    if detection_state
                        .auto_game_mode
                        .load(std::sync::atomic::Ordering::Relaxed)
                    {
                        let enabled = current_game.is_some();
                        detection_state
                            .game_mode
                            .store(enabled, std::sync::atomic::Ordering::Relaxed);
                        if let Some(game_id) = current_game.as_ref() {
                            let _ = detection_events.send(
                                ipc_contract::HostEvent::AutoGameModeTriggered {
                                    game_id: game_id.clone(),
                                },
                            );
                        }
                    }
                    previous_game = current_game;
                }

                for _ in 0..20 {
                    if worker_stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        })
        .expect("Could not start the game detection worker");

    run_message_loop();

    stop_detection.store(true, std::sync::atomic::Ordering::Relaxed);
    if detection_worker.join().is_err() {
        eprintln!("[Andromeda] Game detection worker exited unexpectedly.");
    }

    shutdown();
}
