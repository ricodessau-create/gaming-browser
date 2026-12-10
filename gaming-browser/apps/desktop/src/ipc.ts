// === IPC adapter layer =======================================================
//
// This module is the single boundary between the React UI and the native
// Andromeda host. It mirrors the Rust `ipc-contract` schema one-to-one and
// exposes two things:
//
// 1. `send(command)` — the UI calls this to push a `HostCommand` to the
//    native host (e.g. SetGameMode, SetCpuLimit, PauseTab).
// 2. `subscribe(handler)` — the UI registers a handler that receives
//    `HostEvent` messages pushed from the native host (e.g.
//    ResourceSnapshot, GameDetection, TabUnloaded).
//
// Until the native host is wired up (CEF integration), the bridge runs in
// MOCK mode: it keeps an in-memory copy of the gaming state, applies
// commands to it immediately, and emits synthetic events on a timer so the
// resource monitor and game-detection indicator have something to show.
//
// When the native host is ready, swap the body of `sendCommand` and
// `startEventLoop` for the real transport (WebSocket / postMessage / stdio
// pipe — whichever CEF integration uses). The UI does not change.

// --- Schema (mirrors crates/ipc-contract/src/lib.rs) ------------------------

export const IPC_PROTOCOL_VERSION = 1;

export type PerformanceProfileKind = "low_end" | "balanced" | "high_end";
export type NetworkProfileKind = "gaming_priority" | "balanced" | "unlimited";

export type ShieldSettings = {
  block_ads: boolean;
  block_trackers: boolean;
  enforce_https: boolean;
  block_fingerprinting: boolean;
};

export type GamingSidebarPanel = {
  id: string;
  name: string;
  url: string;
  icon_kind: string;
};

export type TabResourceMetric = {
  tab_id: string;
  cpu_percent: number;
  ram_bytes: number;
  last_used_ticks: number;
};

export type ResourceSnapshot = {
  total_cpu_percent: number;
  total_ram_bytes: number;
  tabs: TabResourceMetric[];
};

export type HostCommand =
  | { type: "create_tab"; payload: { url: string } }
  | { type: "close_tab"; payload: { tab_id: string } }
  | { type: "activate_tab"; payload: { tab_id: string } }
  | { type: "navigate"; payload: { tab_id: string; url: string } }
  | { type: "set_game_mode"; payload: { enabled: boolean } }
  | { type: "set_performance_profile"; payload: { profile: PerformanceProfileKind } }
  | { type: "set_cpu_limit"; payload: { cores: number | null } }
  | { type: "set_ram_limit"; payload: { bytes: number | null } }
  | { type: "set_bandwidth_limit"; payload: { bytes_per_second: number | null } }
  | { type: "set_network_profile"; payload: { profile: NetworkProfileKind } }
  | { type: "set_emergency_mode"; payload: { enabled: boolean } }
  | { type: "set_auto_game_mode"; payload: { enabled: boolean } }
  | { type: "set_shield_settings_for_active_tab"; payload: { settings: ShieldSettings } }
  | { type: "pause_tab"; payload: { tab_id: string } }
  | { type: "unload_tab"; payload: { tab_id: string } }
  | { type: "restore_tab"; payload: { tab_id: string } }
  | { type: "set_gaming_sidebar"; payload: { panels: GamingSidebarPanel[] } }
  | { type: "open_sidebar_panel"; payload: { panel_id: string } };

export type HostEvent =
  | { type: "resource_snapshot"; payload: { snapshot: ResourceSnapshot } }
  | { type: "game_detection"; payload: { game_id: string | null } }
  | { type: "tab_unloaded"; payload: { tab_id: string } }
  | {
      type: "shield_settings_changed";
      payload: { tab_id: string; settings: ShieldSettings };
    }
  | { type: "auto_game_mode_triggered"; payload: { game_id: string } };

export type HostEventHandler = (event: HostEvent) => void;

// --- Transport ---------------------------------------------------------------
//
// The transport is a tiny interface so the mock and the real implementation
// can both implement it. `send` pushes a command; `onEvent` registers a
// handler. The mock transport also starts a synthetic event loop so the
// UI has live data to render.

interface Transport {
  send(command: HostCommand): void;
  onEvent(handler: HostEventHandler): () => void;
}

// --- Mock transport ----------------------------------------------------------
//
// In-memory state that the mock transport mutates in response to commands.
// The event loop emits a `resource_snapshot` event every 2 seconds with
// deterministic pseudo-random per-tab metrics, matching the shape the real
// host will eventually send.

type MockState = {
  gameMode: boolean;
  profile: PerformanceProfileKind;
  cpuCores: number | null;
  ramBytes: number | null;
  bandwidthBytes: number | null;
  networkProfile: NetworkProfileKind;
  emergencyMode: boolean;
  autoGameMode: boolean;
  matchedGameId: string | null;
  tabs: { id: string; cpu_percent: number; ram_bytes: number; last_used_ticks: number }[];
};

const mockState: MockState = {
  gameMode: false,
  profile: "balanced",
  cpuCores: 6,
  ramBytes: 4 * 1024 * 1024 * 1024,
  bandwidthBytes: 5 * 1_000_000,
  networkProfile: "gaming_priority",
  emergencyMode: false,
  autoGameMode: true,
  matchedGameId: null,
  tabs: [{ id: "tab-1", cpu_percent: 16, ram_bytes: 217 * 1024 * 1024, last_used_ticks: 0 }],
};

function applyCommand(command: HostCommand): void {
  switch (command.type) {
    case "set_game_mode":
      mockState.gameMode = command.payload.enabled;
      break;
    case "set_performance_profile":
      mockState.profile = command.payload.profile;
      break;
    case "set_cpu_limit":
      mockState.cpuCores = command.payload.cores;
      break;
    case "set_ram_limit":
      mockState.ramBytes = command.payload.bytes;
      break;
    case "set_bandwidth_limit":
      mockState.bandwidthBytes = command.payload.bytes_per_second;
      break;
    case "set_network_profile":
      mockState.networkProfile = command.payload.profile;
      break;
    case "set_emergency_mode":
      mockState.emergencyMode = command.payload.enabled;
      break;
    case "set_auto_game_mode":
      mockState.autoGameMode = command.payload.enabled;
      break;
    case "pause_tab": {
      const tab = mockState.tabs.find((t) => t.id === command.payload.tab_id);
      if (tab) {
        tab.cpu_percent = 0;
        tab.ram_bytes = 0;
      }
      break;
    }
    case "unload_tab": {
      const tab = mockState.tabs.find((t) => t.id === command.payload.tab_id);
      if (tab) {
        tab.cpu_percent = 0;
        tab.ram_bytes = 0;
      }
      break;
    }
    case "restore_tab": {
      // Restore resets the tab to a live state with fresh mock metrics.
      const tab = mockState.tabs.find((t) => t.id === command.payload.tab_id);
      if (tab) {
        tab.cpu_percent = 12;
        tab.ram_bytes = 150 * 1024 * 1024;
      }
      break;
    }
    // The remaining commands are tab/sidebar/shield mutations that the UI
    // already handles locally; the mock transport does not need to track
    // them for the resource monitor.
    default:
      break;
  }
}

function createMockTransport(): Transport {
  const handlers = new Set<HostEventHandler>();
  let timer: ReturnType<typeof setInterval> | null = null;

  function emit(event: HostEvent): void {
    for (const handler of handlers) {
      handler(event);
    }
  }

  function startLoop(): void {
    if (timer !== null) return;
    timer = setInterval(() => {
      // Synthetic resource snapshot: jitter the existing tab metrics so the
      // resource monitor shows live movement.
      for (const tab of mockState.tabs) {
        if (tab.cpu_percent > 0) {
          tab.cpu_percent = Math.max(
            1,
            Math.min(99, tab.cpu_percent + Math.floor(Math.random() * 7) - 3)
          );
        }
        tab.last_used_ticks += 1;
      }
      const totalCpu = mockState.tabs.reduce((sum, t) => sum + t.cpu_percent, 0);
      const totalRam = mockState.tabs.reduce((sum, t) => sum + t.ram_bytes, 0);
      emit({
        type: "resource_snapshot",
        payload: {
          snapshot: {
            total_cpu_percent: totalCpu,
            total_ram_bytes: totalRam,
            tabs: mockState.tabs.map((t) => ({
              tab_id: t.id,
              cpu_percent: t.cpu_percent,
              ram_bytes: t.ram_bytes,
              last_used_ticks: t.last_used_ticks,
            })),
          },
        },
      });
    }, 2000);
  }

  return {
    send(command: HostCommand): void {
      applyCommand(command);
      // If the command toggles auto-game-mode on and a game is detected,
      // emit the auto_game_mode_triggered event.
      if (
        command.type === "set_auto_game_mode" &&
        command.payload.enabled &&
        mockState.matchedGameId
      ) {
        emit({
          type: "auto_game_mode_triggered",
          payload: { game_id: mockState.matchedGameId },
        });
      }
    },
    onEvent(handler: HostEventHandler): () => void {
      handlers.add(handler);
      startLoop();
      return () => {
        handlers.delete(handler);
      };
    },
  };
}

// --- Native WebSocket transport --------------------------------------------
// The native host supplies a loopback-only endpoint and a one-process token
// in the initial browser URL. No endpoint or token is accepted from storage.
function createNativeTransport(endpoint: string, token: string): Transport {
  const handlers = new Set<HostEventHandler>();
  const pending: HostCommand[] = [];
  let socket: WebSocket | null = null;
  let authenticated = false;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

  function scheduleReconnect(): void {
    authenticated = false;
    if (reconnectTimer !== null) return;
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      connect();
    }, 1000);
  }

  function connect(): void {
    try {
      socket = new WebSocket(endpoint);
    } catch {
      scheduleReconnect();
      return;
    }
    socket.addEventListener("open", () => {
      socket?.send(JSON.stringify({ type: "authenticate", token }));
    });
    socket.addEventListener("message", (message) => {
      if (typeof message.data !== "string") return;
      let parsed: unknown;
      try { parsed = JSON.parse(message.data); } catch { return; }
      if (!authenticated) {
        if (typeof parsed === "object" && parsed !== null && "type" in parsed && parsed.type === "authenticated") {
          authenticated = true;
          while (pending.length > 0 && socket?.readyState === WebSocket.OPEN) {
            socket.send(JSON.stringify({ protocol_version: IPC_PROTOCOL_VERSION, request_id: crypto.randomUUID(), payload: pending.shift() }));
          }
        }
        return;
      }
      if (typeof parsed !== "object" || parsed === null || !("protocol_version" in parsed) || !("payload" in parsed)) return;
      const envelope = parsed as { protocol_version: number; payload: HostEvent };
      if (envelope.protocol_version !== IPC_PROTOCOL_VERSION || !envelope.payload || typeof envelope.payload.type !== "string") return;
      for (const handler of handlers) handler(envelope.payload);
    });
    socket.addEventListener("close", scheduleReconnect);
    socket.addEventListener("error", () => { socket?.close(); });
  }

  connect();
  return {
    send(command: HostCommand): void {
      if (authenticated && socket?.readyState === WebSocket.OPEN) {
        socket.send(JSON.stringify({ protocol_version: IPC_PROTOCOL_VERSION, request_id: crypto.randomUUID(), payload: command }));
      } else {
        if (pending.length >= 64) pending.shift();
        pending.push(command);
      }
    },
    onEvent(handler: HostEventHandler): () => void {
      handlers.add(handler);
      return () => handlers.delete(handler);
    }
  };
}

// --- Public API --------------------------------------------------------------

function createTransport(): Transport {
  const params = new URLSearchParams(window.location.search);
  const endpoint = params.get("andromeda_ipc");
  const token = params.get("andromeda_token");
  if (endpoint && token) {
    try {
      const url = new URL(endpoint);
      if (url.protocol === "ws:" && (url.hostname === "127.0.0.1" || url.hostname === "localhost")) {
        return createNativeTransport(url.toString(), token);
      }
    } catch { /* Invalid native bootstrap data falls back to the local mock. */ }
  }
  return createMockTransport();
}

const transport: Transport = createTransport();

/** Push a command to the native host (or the mock bridge in development). */
export function send(command: HostCommand): void {
  transport.send(command);
}

/** Subscribe to host events. Returns an unsubscribe function. */
export function subscribe(handler: HostEventHandler): () => void {
  return transport.onEvent(handler);
}
