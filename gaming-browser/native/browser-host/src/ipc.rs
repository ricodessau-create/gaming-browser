use std::{
    io::ErrorKind,
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use ipc_contract::{
    decode_command, encode_event, HostCommand, HostEvent, IpcEnvelope, IPC_PROTOCOL_VERSION,
};
use tungstenite::{accept_with_config, Error as WsError, Message, WebSocketConfig};
use uuid::Uuid;

const MAX_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Clone)]
pub struct IpcState {
    pub game_mode: Arc<AtomicBool>,
    pub auto_game_mode: Arc<AtomicBool>,
}

pub struct IpcServer {
    pub endpoint: String,
    pub token: String,
    pub state: IpcState,
    events: Sender<HostEvent>,
}

impl IpcServer {
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let token = Uuid::new_v4().to_string();
        let (events, receiver) = mpsc::channel();
        let state = IpcState {
            game_mode: Arc::new(AtomicBool::new(false)),
            auto_game_mode: Arc::new(AtomicBool::new(true)),
        };
        let worker_state = state.clone();
        let worker_token = token.clone();

        thread::Builder::new()
            .name("andromeda-ipc-server".into())
            .spawn(move || {
                loop {
                    match listener.accept() {
                        Ok((stream, _peer)) => {
                            if let Err(error) = serve_client(stream, &worker_token, &receiver, &worker_state) {
                                eprintln!("[Andromeda IPC] Client disconnected: {error}");
                            }
                        }
                        Err(error) if error.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(25));
                        }
                        Err(error) => {
                            eprintln!("[Andromeda IPC] Listener failed: {error}");
                            break;
                        }
                    }
                }
            })?;

        Ok(Self {
            endpoint: format!("ws://127.0.0.1:{port}"),
            token,
            state,
            events,
        })
    }

    pub fn emit(&self, event: HostEvent) {
        let _ = self.events.send(event);
    }

    pub fn event_sender(&self) -> Sender<HostEvent> {
        self.events.clone()
    }
}

fn serve_client(
    stream: TcpStream,
    expected_token: &str,
    events: &Receiver<HostEvent>,
    state: &IpcState,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    let config = WebSocketConfig {
        max_message_size: Some(MAX_MESSAGE_BYTES),
        max_frame_size: Some(MAX_MESSAGE_BYTES),
        ..Default::default()
    };
    let mut socket = accept_with_config(stream, Some(config)).map_err(|error| error.to_string())?;
    socket
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(75)))
        .map_err(|error| error.to_string())?;

    let auth_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if Instant::now() >= auth_deadline {
            return Err("authentication timed out".into());
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                let value: serde_json::Value =
                    serde_json::from_str(text.as_ref()).map_err(|_| "invalid auth JSON")?;
                if value.get("type").and_then(|v| v.as_str()) != Some("authenticate")
                    || value.get("token").and_then(|v| v.as_str()) != Some(expected_token)
                {
                    return Err("authentication rejected".into());
                }
                socket
                    .send(Message::Text(r#"{"type":"authenticated"}"#.into()))
                    .map_err(|error| error.to_string())?;
                break;
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => return Err("expected authentication message".into()),
            Err(WsError::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(error.to_string()),
        }
    }

    loop {
        while let Ok(event) = events.try_recv() {
            let envelope = IpcEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: Uuid::new_v4(),
                payload: event,
            };
            let bytes = encode_event(&envelope).map_err(|error| error.to_string())?;
            let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
            socket
                .send(Message::Text(text.into()))
                .map_err(|error| error.to_string())?;
        }

        match socket.read() {
            Ok(Message::Text(text)) => {
                let envelope = decode_command(text.as_bytes(), MAX_MESSAGE_BYTES)
                    .map_err(|error| error.to_string())?;
                match envelope.payload {
                    HostCommand::SetGameMode { enabled } => {
                        state.game_mode.store(enabled, Ordering::Relaxed);
                    }
                    HostCommand::SetAutoGameMode { enabled } => {
                        state.auto_game_mode.store(enabled, Ordering::Relaxed);
                    }
                    // Other commands remain intentionally unsupported until
                    // their native CEF/OS adapters are implemented.
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => {}
            Err(WsError::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
}
