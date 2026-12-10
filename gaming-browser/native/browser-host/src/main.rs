#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use cef::*;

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
            let requested_url = if !requested_url.is_empty() {
                requested_url
            } else if let Ok(configured_url) = std::env::var("ANDROMEDA_UI_URL") {
                configured_url
            } else {
                "http://127.0.0.1:5173/".to_string()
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

    // Run real OS process detection off the CEF UI thread. The scanner keeps
    // its sysinfo cache between polls; it does not change Game Mode yet because
    // the versioned UI IPC transport is not connected at this stage.
    let stop_detection = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_stop = std::sync::Arc::clone(&stop_detection);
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
