import { useEffect, useMemo, useState, type FormEvent } from "react";
import { send, subscribe } from "./ipc";
import {
  Activity,
  ArrowLeft,
  ArrowRight,
  Bookmark,
  Cpu,
  Download,
  Flame,
  Gamepad2,
  Gauge,
  Globe,
  Headphones,
  History,
  Home,
  Lock,
  MemoryStick,
  Menu,
  MessageSquare,
  Music,
  Network,
  Pause,
  Pin,
  Play,
  Plus,
  Power,
  RefreshCw,
  Search,
  Settings,
  Shield,
  ShieldOff,
  Sparkles,
  Target,
  Volume2,
  Wifi,
  X,
  Zap,
  type LucideIcon
} from "lucide-react";

// === Types ====================================================================
//
// These mirror the Rust `ipc-contract` schema one-to-one. The UI talks to the
// native host through a versioned IPC boundary; until that boundary is wired
// up, the UI runs in mock mode with deterministic per-tab resource metrics.

type PerformanceProfileKind = "low_end" | "balanced" | "high_end";
type NetworkProfileKind = "gaming_priority" | "balanced" | "unlimited";

type ShieldSettings = {
  block_ads: boolean;
  block_trackers: boolean;
  enforce_https: boolean;
  block_fingerprinting: boolean;
};

type GamingSidebarPanel = {
  id: string;
  name: string;
  url: string;
  icon_kind: string;
};

type BrowserTab = {
  id: number;
  title: string;
  address: string;
  history: string[];
  historyIndex: number;
  pinned: boolean;
  muted: boolean;
  shield: ShieldSettings;
  paused: boolean;
  unloaded: boolean;
};

type TabMetric = {
  tabId: number;
  cpuPercent: number;
  ramBytes: number;
  lastUsedTicks: number;
};

type ModalType = "game-mode" | "resource-monitor" | null;

// === Constants ================================================================

const START_URL = "andromeda://start";

const initialTabs: BrowserTab[] = [
  {
    id: 1,
    title: "Startseite",
    address: START_URL,
    history: [START_URL],
    historyIndex: 0,
    pinned: false,
    muted: false,
    shield: fullShield(),
    paused: false,
    unloaded: false
  }
];

const DEFAULT_SIDEBAR_PANELS: GamingSidebarPanel[] = [
  { id: "discord", name: "Discord", url: "https://discord.com/app", icon_kind: "discord" },
  { id: "twitch", name: "Twitch", url: "https://www.twitch.tv", icon_kind: "twitch" },
  { id: "youtube-music", name: "YouTube Music", url: "https://music.youtube.com", icon_kind: "youtube_music" },
  { id: "soundcloud", name: "SoundCloud", url: "https://soundcloud.com", icon_kind: "soundcloud" },
  { id: "spotify", name: "Spotify", url: "https://open.spotify.com", icon_kind: "spotify" }
];

const PROFILE_PRESETS: Record<PerformanceProfileKind, { label: string; cpu: number; ramGib: number; bandwidthMbps: number }> = {
  low_end: { label: "Low-End", cpu: 4, ramGib: 2, bandwidthMbps: 1 },
  balanced: { label: "Balanced", cpu: 6, ramGib: 4, bandwidthMbps: 5 },
  high_end: { label: "High-End", cpu: 0, ramGib: 0, bandwidthMbps: 0 }
};

// === Helpers ==================================================================

function fullShield(): ShieldSettings {
  return { block_ads: true, block_trackers: true, enforce_https: true, block_fingerprinting: true };
}

function disabledShield(): ShieldSettings {
  return { block_ads: false, block_trackers: false, enforce_https: false, block_fingerprinting: false };
}

function getPageTitle(address: string) {
  if (address === START_URL) return "Startseite";
  try {
    return new URL(address).hostname.replace(/^www\./, "");
  } catch {
    return "Suche";
  }
}

function normalizeAddress(value: string) {
  const trimmed = value.trim();
  if (!trimmed) return START_URL;
  if (trimmed.startsWith("andromeda://")) return trimmed;
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  if (/^[\w-]+\.[a-z]{2,}([/:?#].*)?$/i.test(trimmed)) return `https://${trimmed}`;
  return `https://www.google.com/search?q=${encodeURIComponent(trimmed)}`;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value.toFixed(value >= 100 ? 0 : value >= 10 ? 1 : 2)} ${units[i]}`;
}

function formatBandwidth(mbps: number): string {
  if (mbps === 0) return "Unbegrenzt";
  return `${mbps} MB/s`;
}

// Deterministic mock metrics per tab id, so the resource monitor is stable
// across renders until CEF is wired up. Each tab gets a pseudo-random but
// stable CPU% and RAM footprint derived from its id.
function mockMetricFor(tabId: number, ticks: number): TabMetric {
  const cpu = (tabId * 13) % 23 + 3; // 3..=25 %
  const ramMiB = (tabId * 137) % 384 + 80; // 80..=463 MiB
  return {
    tabId,
    cpuPercent: cpu,
    ramBytes: ramMiB * 1024 * 1024,
    lastUsedTicks: ticks - tabId * 7
  };
}

// === Main component ===========================================================

export default function App() {
  const [tabs, setTabs] = useState<BrowserTab[]>(initialTabs);
  const [activeTabId, setActiveTabId] = useState(1);
  const [addressInput, setAddressInput] = useState(START_URL);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [gamingSidebarOpen, setGamingSidebarOpen] = useState(false);
  const [activeSidebarPanel, setActiveSidebarPanel] = useState<string | null>(null);

  // Gaming state (mirrors browser-core::BrowserState)
  const [gameMode, setGameMode] = useState(false);
  const [profile, setProfile] = useState<PerformanceProfileKind>("balanced");
  const [cpuCores, setCpuCores] = useState<number>(6); // 0 = unlimited
  const [ramGib, setRamGib] = useState<number>(4); // 0 = unlimited
  const [bandwidthMbps, setBandwidthMbps] = useState<number>(5); // 0 = unlimited
  const [networkProfile, setNetworkProfile] = useState<NetworkProfileKind>("gaming_priority");
  const [emergencyMode, setEmergencyMode] = useState(false);
  const [autoGameMode, setAutoGameMode] = useState(true);
  const [matchedGameId, setMatchedGameId] = useState<string | null>(null);

  // Receive native game-detection updates. In browser-only development the
  // IPC adapter transparently keeps its mock transport.
  useEffect(() => {
    return subscribe((event) => {
      if (event.type === "game_detection") {
        setMatchedGameId(event.payload.game_id);
        if (autoGameMode) setGameMode(event.payload.game_id !== null);
      } else if (event.type === "auto_game_mode_triggered") {
        setGameMode(true);
        setMatchedGameId(event.payload.game_id);
      }
    });
  }, [autoGameMode]);

  // UI state for panels/popups
  const [activeModal, setActiveModal] = useState<ModalType>(null);
  const [toolbarPopupOpen, setToolbarPopupOpen] = useState(false);
  const [tickCounter, setTickCounter] = useState(0);

  const activeTab = useMemo(
    () => tabs.find((tab) => tab.id === activeTabId) ?? tabs[0],
    [tabs, activeTabId]
  );

  // Mock per-tab metrics + total
  const { perTabMetrics, totalCpu, totalRam } = useMemo(() => {
    const metrics = tabs.map((t) => mockMetricFor(t.id, tickCounter));
    const live = metrics.filter((m) => {
      const tab = tabs.find((t) => t.id === m.tabId);
      return tab && !tab.paused && !tab.unloaded;
    });
    return {
      perTabMetrics: metrics,
      totalCpu: live.reduce((sum, m) => sum + m.cpuPercent, 0),
      totalRam: live.reduce((sum, m) => sum + m.ramBytes, 0)
    };
  }, [tabs, tickCounter]);

  // Hot Tab Killer ranking: tabs sorted by combined CPU+RAM score, descending.
  const hotTabs = useMemo(() => {
    return tabs
      .filter((t) => !t.pinned && !t.paused && !t.unloaded)
      .map((t) => ({
        tab: t,
        metric: perTabMetrics.find((m) => m.tabId === t.id)
      }))
      .filter((x) => x.metric)
      .sort((a, b) => {
        const am = a.metric as TabMetric;
        const bm = b.metric as TabMetric;
        const sa = am.cpuPercent * 10 + (am.ramBytes / 1024 / 1024 / 1024) * 100;
        const sb = bm.cpuPercent * 10 + (bm.ramBytes / 1024 / 1024 / 1024) * 100;
        return sb - sa;
      });
  }, [tabs, perTabMetrics]);

  // === Tab operations (existing API, unchanged) ===============================

  function navigate(value: string) {
    const address = normalizeAddress(value);
    setTabs((current) =>
      current.map((tab) => {
        if (tab.id !== activeTabId) return tab;
        const history = tab.history.slice(0, tab.historyIndex + 1);
        history.push(address);
        return {
          ...tab,
          address,
          title: getPageTitle(address),
          history,
          historyIndex: history.length - 1
        };
      })
    );
    setAddressInput(address);
  }

  function createTab() {
    const id = Math.max(0, ...tabs.map((tab) => tab.id)) + 1;
    const newTab: BrowserTab = {
      id,
      title: "Neuer Tab",
      address: START_URL,
      history: [START_URL],
      historyIndex: 0,
      pinned: false,
      muted: false,
      shield: fullShield(),
      paused: false,
      unloaded: false
    };
    setTabs((current) => [...current, newTab]);
    setActiveTabId(id);
    setAddressInput(START_URL);
  }

  function moveInHistory(direction: -1 | 1) {
    const nextIndex = activeTab.historyIndex + direction;
    if (nextIndex < 0 || nextIndex >= activeTab.history.length) return;
    const address = activeTab.history[nextIndex];
    setTabs((current) =>
      current.map((tab) =>
        tab.id === activeTabId
          ? { ...tab, address, title: getPageTitle(address), historyIndex: nextIndex }
          : tab
      )
    );
    setAddressInput(address);
  }

  function closeTab(id: number) {
    if (tabs.length === 1) {
      setTabs(initialTabs);
      setActiveTabId(1);
      setAddressInput(START_URL);
      return;
    }
    const remaining = tabs.filter((tab) => tab.id !== id);
    setTabs(remaining);
    if (activeTabId === id) {
      const nextTab = remaining[remaining.length - 1];
      setActiveTabId(nextTab.id);
      setAddressInput(nextTab.address);
    }
  }

  function selectTab(tab: BrowserTab) {
    setActiveTabId(tab.id);
    setAddressInput(tab.address);
    setTickCounter((t) => t + 1);
  }

  function togglePinTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, pinned: !t.pinned } : t)));
  }

  function toggleMuteTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, muted: !t.muted } : t)));
  }

  // === Gaming operations (mirrors browser-core mutators) ======================

  function applyProfile(p: PerformanceProfileKind) {
    setProfile(p);
    const preset = PROFILE_PRESETS[p];
    setCpuCores(preset.cpu);
    setRamGib(preset.ramGib);
    setBandwidthMbps(preset.bandwidthMbps);
  }

  function toggleGameMode() {
    setGameMode((current) => {
      const next = !current;
      send({ type: "set_game_mode", payload: { enabled: next } });
      return next;
    });
  }

  function toggleEmergencyMode() {
    setEmergencyMode((e) => !e);
  }

  function toggleAutoGameMode() {
    setAutoGameMode((current) => {
      const next = !current;
      send({ type: "set_auto_game_mode", payload: { enabled: next } });
      return next;
    });
  }

  function toggleShieldsForActiveTab() {
    setTabs((current) =>
      current.map((t) =>
        t.id === activeTabId
          ? { ...t, shield: t.shield.block_ads ? disabledShield() : fullShield() }
          : t
      )
    );
  }

  function toggleShieldFlag(flag: keyof ShieldSettings) {
    setTabs((current) =>
      current.map((t) =>
        t.id === activeTabId
          ? { ...t, shield: { ...t.shield, [flag]: !t.shield[flag] } }
          : t
      )
    );
  }

  function pauseTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, paused: true } : t)));
  }

  function resumeTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, paused: false } : t)));
  }

  function unloadTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, unloaded: true } : t)));
  }

  function restoreTab(id: number) {
    setTabs((current) => current.map((t) => (t.id === id ? { ...t, unloaded: false } : t)));
  }

  function simulateGameDetection() {
    // Mock toggle for the auto-game-mode demo: clicking the toolbar popup's
    // "Detect Valorant" button flips the matched game between null and
    // "valorant" so the user can see how the UI reacts when a known game
    // launches. When auto game-mode is enabled, game-mode also turns on.
    setMatchedGameId((prev) => {
      const next = prev === null ? "valorant" : null;
      if (autoGameMode && next !== null) setGameMode(true);
      if (autoGameMode && next === null) setGameMode(false);
      return next;
    });
  }

  function openSidebarPanel(panel: GamingSidebarPanel) {
    setActiveSidebarPanel(panel.id);
    // In a real browser this would open the panel URL in a narrow webview
    // pinned to the right. In the prototype we just navigate the active
    // tab so the user can see the destination.
    navigate(panel.url);
  }

  function submitAddress(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    navigate(addressInput);
  }

  // === Render ==================================================================

  return (
    <main className="browser-shell">
      <header className="titlebar">
        <div className="brand-area">
          <div className="brand-symbol">
            <span>A</span>
            <div className="brand-orbit" />
          </div>
          <div className="brand-copy">
            <span className="brand-name">ANDROMEDA</span>
            <span className="brand-subtitle">BROWSER</span>
          </div>
        </div>

        <div className="window-caption">
          <span className={`engine-indicator ${gameMode ? "active-game" : ""}`} />
          <span>
            {gameMode
              ? `Game-Modus aktiv${matchedGameId ? ` · ${matchedGameId}` : ""}`
              : "Browser-Engine wird vorbereitet"}
          </span>
        </div>

        <div className="window-actions">
          <button className="window-button" aria-label="Minimieren">
            <span className="minimize-icon" />
          </button>
          <button className="window-button" aria-label="Maximieren">
            <span className="maximize-icon" />
          </button>
          <button className="window-button close-window" aria-label="Schließen">
            <X size={15} />
          </button>
        </div>
      </header>

      <section className="tabbar">
        <div className="tabs-list">
          {tabs.map((tab) => {
            const metric = perTabMetrics.find((m) => m.tabId === tab.id);
            return (
              <button
                className={`browser-tab ${tab.id === activeTabId ? "active" : ""} ${tab.paused ? "paused" : ""} ${tab.unloaded ? "unloaded" : ""}`}
                key={tab.id}
                onClick={() => selectTab(tab)}
                title={tab.unloaded ? "Tab entladen — klicken zum Wiederherstellen" : undefined}
              >
                {tab.pinned && <Pin size={11} className="tab-pin" />}
                {tab.muted && <Volume2 size={11} className="tab-mute" />}
                {tab.paused && <Pause size={11} className="tab-pause" />}
                {!tab.paused && !tab.unloaded && !tab.pinned && !tab.muted && <Globe size={14} />}
                <span>{tab.title}</span>
                {metric && !tab.unloaded && !tab.paused && (
                  <span className="tab-resource-pip" title={`${metric.cpuPercent}% CPU · ${formatBytes(metric.ramBytes)}`}>
                    {metric.cpuPercent}%
                  </span>
                )}
                <span
                  className="tab-close"
                  onClick={(event) => {
                    event.stopPropagation();
                    if (tab.unloaded) restoreTab(tab.id);
                    else closeTab(tab.id);
                  }}
                >
                  {tab.unloaded ? <Play size={12} /> : <X size={12} />}
                </span>
              </button>
            );
          })}
          <button className="new-tab-button" onClick={createTab} aria-label="Neuer Tab">
            <Plus size={17} />
          </button>
        </div>
      </section>

      <section className="navigation-bar">
        <div className="navigation-controls">
          <button className="toolbar-button" aria-label="Zurück" disabled={activeTab.historyIndex === 0} onClick={() => moveInHistory(-1)}>
            <ArrowLeft size={17} />
          </button>
          <button className="toolbar-button" aria-label="Vorwärts" disabled={activeTab.historyIndex >= activeTab.history.length - 1} onClick={() => moveInHistory(1)}>
            <ArrowRight size={17} />
          </button>
          <button className="toolbar-button" aria-label="Neu laden" onClick={() => navigate(activeTab.address)}>
            <RefreshCw size={16} />
          </button>
          <button className="toolbar-button" aria-label="Startseite" onClick={() => navigate(START_URL)}>
            <Home size={16} />
          </button>
        </div>

        <form className="address-form" onSubmit={submitAddress}>
          <button
            type="button"
            className={`address-security ${activeTab.shield.block_ads ? "" : "shield-off"}`}
            onClick={toggleShieldsForActiveTab}
            aria-label={activeTab.shield.block_ads ? "Shields aktiv — klicken zum Deaktivieren" : "Shields deaktiviert — klicken zum Aktivieren"}
            title={activeTab.shield.block_ads ? "Brave Shields: Tracker & Werbung blockiert" : "Brave Shields: deaktiviert für diese Seite"}
          >
            {activeTab.shield.block_ads ? <Shield size={15} /> : <ShieldOff size={15} />}
          </button>
          {activeTab.shield.enforce_https && <Lock size={12} className="address-lock" />}
          <input
            value={addressInput}
            onChange={(event) => setAddressInput(event.target.value)}
            aria-label="Adresse oder Suchbegriff"
            spellCheck={false}
          />
          <button type="submit" className="address-search" aria-label="Öffnen">
            <Search size={17} />
          </button>
        </form>

        <div className="toolbar-right">
          {/* Toolbar Game-Mode button + popup */}
          <div className="toolbar-game-mode-wrapper">
            <button
              className={`toolbar-button game-mode-button ${gameMode ? "active" : ""}`}
              onClick={() => setToolbarPopupOpen((o) => !o)}
              aria-label="Game-Modus Schnellzugriff"
              title="Game-Modus Schnellzugriff"
            >
              <Gamepad2 size={17} />
            </button>
            {toolbarPopupOpen && (
              <div className="toolbar-popup" role="menu">
                <div className="popup-header">
                  <Zap size={14} />
                  <strong>Game-Modus</strong>
                  <button
                    className={`toggle ${gameMode ? "enabled" : ""}`}
                    onClick={toggleGameMode}
                    aria-label="Game-Modus umschalten"
                  >
                    <span />
                  </button>
                </div>
                <div className="popup-state">
                  <span className={`status-dot ${gameMode ? "active" : ""}`} />
                  {gameMode ? "Aktiviert" : "Deaktiviert"}
                  {matchedGameId && <span className="popup-game"> · {matchedGameId}</span>}
                </div>
                <div className="popup-row">
                  <span>Profil</span>
                  <strong>{PROFILE_PRESETS[profile].label}</strong>
                </div>
                <div className="popup-row">
                  <span>CPU-Limit</span>
                  <strong>{cpuCores === 0 ? "Unbegrenzt" : `${cpuCores} Kerne`}</strong>
                </div>
                <div className="popup-row">
                  <span>RAM-Limit</span>
                  <strong>{ramGib === 0 ? "Unbegrenzt" : `${ramGib} GiB`}</strong>
                </div>
                <div className="popup-row">
                  <span>Netzwerk</span>
                  <strong>{formatBandwidth(bandwidthMbps)}</strong>
                </div>
                <button className="popup-action" onClick={() => { setActiveModal("game-mode"); setToolbarPopupOpen(false); }}>
                  <Settings size={13} />
                  Kontrollzentrum öffnen
                </button>
                <button className="popup-action secondary" onClick={() => { setActiveModal("resource-monitor"); setToolbarPopupOpen(false); }}>
                  <Gauge size={13} />
                  Ressourcenmonitor
                </button>
                <button className="popup-action secondary" onClick={simulateGameDetection}>
                  <Target size={13} />
                  {matchedGameId ? "Spielerkennung zurücksetzen" : "Valorant-Erkennung simulieren"}
                </button>
              </div>
            )}
          </div>
          <button className="toolbar-button" aria-label="Lesezeichen">
            <Bookmark size={17} />
          </button>
          <button className="toolbar-button" aria-label="Downloads">
            <Download size={17} />
          </button>
          <button
            className={`toolbar-button ${gamingSidebarOpen ? "active" : ""}`}
            onClick={() => setGamingSidebarOpen((o) => !o)}
            aria-label="Gaming-Seitenleiste umschalten"
            title="Gaming-Seitenleiste (Discord, Twitch, Musik)"
          >
            <MessageSquare size={17} />
          </button>
          <button className="profile-button" aria-label="Profil">
            A
          </button>
        </div>
      </section>

      {toolbarPopupOpen && <div className="popup-backdrop" onClick={() => setToolbarPopupOpen(false)} />}

      <div className="workspace">
        {sidebarOpen && (
          <aside className="sidebar">
            <div className="sidebar-section">
              <span className="sidebar-label">NAVIGATION</span>
              <button className="sidebar-item selected">
                <Home size={17} />
                <span>Startseite</span>
              </button>
              <button className="sidebar-item">
                <History size={17} />
                <span>Verlauf</span>
              </button>
              <button className="sidebar-item">
                <Bookmark size={17} />
                <span>Lesezeichen</span>
              </button>
              <button className="sidebar-item">
                <Download size={17} />
                <span>Downloads</span>
              </button>
            </div>

            <div className="sidebar-section">
              <span className="sidebar-label">GAMING</span>
              <button
                className={`sidebar-item ${activeModal === "game-mode" ? "selected" : ""}`}
                onClick={() => setActiveModal("game-mode")}
              >
                <Gamepad2 size={17} />
                <span>Leistungssteuerung</span>
                {gameMode && <span className="sidebar-pill">AN</span>}
              </button>
              <button
                className={`sidebar-item ${activeModal === "resource-monitor" ? "selected" : ""}`}
                onClick={() => setActiveModal("resource-monitor")}
              >
                <Gauge size={17} />
                <span>Ressourcenmonitor</span>
              </button>
              <button className="sidebar-item" onClick={toggleGameMode}>
                <Zap size={17} />
                <span>Game-Modus {gameMode ? "stoppen" : "starten"}</span>
              </button>
              {emergencyMode ? (
                <button className="sidebar-item emergency" onClick={toggleEmergencyMode}>
                  <Power size={17} />
                  <span>Notfallmodus beenden</span>
                </button>
              ) : (
                <button className="sidebar-item" onClick={toggleEmergencyMode}>
                  <Power size={17} />
                  <span>Notfallmodus</span>
                </button>
              )}
            </div>

            <div className="sidebar-bottom">
              <button className="sidebar-item">
                <Settings size={17} />
                <span>Einstellungen</span>
              </button>
              <div className="sidebar-version">ANDROMEDA 0.1.0</div>
            </div>
          </aside>
        )}

        <section className="page-area">
          <div className="page-toolbar">
            <button
              className="toolbar-button"
              onClick={() => setSidebarOpen((open) => !open)}
              aria-label="Seitenleiste umschalten"
            >
              <Menu size={18} />
            </button>
            <div className="breadcrumb">
              <span>Andromeda</span>
              <span>/</span>
              <strong>{activeTab.title}</strong>
              {activeTab.paused && <span className="breadcrumb-tag">pausiert</span>}
              {activeTab.unloaded && <span className="breadcrumb-tag">entladen</span>}
            </div>
            <div className="page-toolbar-right">
              {activeTab.pinned && <Pin size={13} />}
              <button
                className="page-toolbar-chip"
                onClick={() => togglePinTab(activeTabId)}
                title={activeTab.pinned ? "Tab lösen" : "Tab anheften"}
              >
                <Pin size={13} /> {activeTab.pinned ? "Angeheftet" : "Anheften"}
              </button>
              <button
                className="page-toolbar-chip"
                onClick={() => toggleMuteTab(activeTabId)}
                title={activeTab.muted ? "Tab entstummen" : "Tab stummschalten"}
              >
                <Volume2 size={13} /> {activeTab.muted ? "Stumm" : "Stumm"}
              </button>
              <span className="preview-label">DESKTOP PREVIEW</span>
            </div>
          </div>

          {activeTab.address === START_URL ? (
            <div className="start-page">
              <div className="hero-glow" />
              <div className="hero-content">
                <div className="hero-eyebrow">
                  <Sparkles size={14} />
                  <span>YOUR NEXT LEVEL EXPERIENCE</span>
                </div>

                <div className="hero-logo">
                  <div className="hero-emblem">
                    <span>A</span>
                    <div className="hero-orbit" />
                  </div>
                  <div className="hero-wordmark">
                    <span>ANDROMEDA</span>
                    <strong>BROWSER</strong>
                  </div>
                </div>

                <h1>Dein Browser.<br />Dein Universum.</h1>
                <p className="hero-description">
                  Entwickelt für Geschwindigkeit. Optimiert fürs Gaming.
                  Bereit für dein nächstes Level.
                </p>

                <form className="hero-search" onSubmit={submitAddress}>
                  <Search size={20} />
                  <input
                    value={addressInput === START_URL ? "" : addressInput}
                    onChange={(event) => setAddressInput(event.target.value)}
                    placeholder="Suche im Web oder gib eine Adresse ein ..."
                    aria-label="Websuche"
                  />
                  <button type="submit">
                    Los <ArrowRight size={17} />
                  </button>
                </form>

                <div className="quick-links">
                  <button onClick={() => navigate("https://www.google.com")}>Google</button>
                  <button onClick={() => navigate("https://www.youtube.com")}>YouTube</button>
                  <button onClick={() => navigate("https://www.twitch.tv")}>Twitch</button>
                  <button onClick={() => navigate("https://store.steampowered.com")}>Steam</button>
                </div>
              </div>

              <div className="dashboard-grid">
                <article className="dashboard-card">
                  <div className="card-heading">
                    <div className="card-icon purple"><Zap size={18} /></div>
                    <div>
                      <strong>Game-Modus</strong>
                      <span>Profile · Limiter · Auto-Erkennung</span>
                    </div>
                    <button
                      className={`toggle ${gameMode ? "enabled" : ""}`}
                      onClick={toggleGameMode}
                      aria-label="Game-Modus umschalten"
                    >
                      <span />
                    </button>
                  </div>
                  <div className="card-status">
                    <span className={`status-dot ${gameMode ? "active" : ""}`} />
                    {gameMode
                      ? `Aktiviert · ${PROFILE_PRESETS[profile].label}`
                      : "Deaktiviert — klicke für Leistungssteuerung"}
                  </div>
                  <button className="card-action" onClick={() => setActiveModal("game-mode")}>
                    Kontrollzentrum öffnen <ArrowRight size={13} />
                  </button>
                </article>

                <article className="dashboard-card">
                  <div className="card-heading">
                    <div className="card-icon blue"><Cpu size={18} /></div>
                    <div>
                      <strong>Ressourcenmonitor</strong>
                      <span>CPU · RAM · Hot Tab Killer</span>
                    </div>
                  </div>
                  <div className="system-monitor-row">
                    <div>
                      <span>CPU</span>
                      <strong>{totalCpu}%</strong>
                    </div>
                    <div>
                      <span>RAM</span>
                      <strong>{formatBytes(totalRam)}</strong>
                    </div>
                    <div>
                      <span>Tabs</span>
                      <strong>{tabs.filter((t) => !t.unloaded).length}</strong>
                    </div>
                  </div>
                  <button className="card-action" onClick={() => setActiveModal("resource-monitor")}>
                    Monitor öffnen <ArrowRight size={13} />
                  </button>
                </article>
              </div>

              <div className="engine-notice">
                <Sparkles size={18} />
                <div>
                  <strong>Andromeda wird aufgebaut</strong>
                  <span>
                    Die Oberfläche steht. Die native Browser-Engine wird als
                    nächster Entwicklungsschritt integriert; Ressourcenmetriken
                    sind bis dahin mock-basiert.
                  </span>
                </div>
              </div>
            </div>
          ) : (
            <div className="engine-placeholder">
              <Globe size={42} />
              <h2>{activeTab.title}</h2>
              <p>{activeTab.address}</p>
              <span>
                {activeTab.paused
                  ? "Tab pausiert — klicke auf Play im Tab, um fortzufahren."
                  : activeTab.unloaded
                    ? "Tab entladen — klicke auf Play im Tab, um neu zu laden."
                    : "Die native Browser-Engine ist noch nicht verbunden."}
              </span>
              {(activeTab.paused || activeTab.unloaded) && (
                <button className="engine-restore" onClick={() => restoreTab(activeTabId)}>
                  <Play size={14} /> Tab wiederherstellen
                </button>
              )}
            </div>
          )}
        </section>

        {gamingSidebarOpen && (
          <aside className="gaming-sidebar">
            <div className="gaming-sidebar-header">
              <strong>GAMING-PANEL</strong>
              <button
                className="gaming-sidebar-close"
                onClick={() => { setGamingSidebarOpen(false); setActiveSidebarPanel(null); }}
                aria-label="Gaming-Seitenleiste schließen"
              >
                <X size={14} />
              </button>
            </div>
            <div className="gaming-sidebar-list">
              {DEFAULT_SIDEBAR_PANELS.map((panel) => (
                <button
                  key={panel.id}
                  className={`gaming-sidebar-panel ${activeSidebarPanel === panel.id ? "active" : ""}`}
                  onClick={() => openSidebarPanel(panel)}
                >
                  <SidebarPanelIcon iconKind={panel.icon_kind} />
                  <span>{panel.name}</span>
                </button>
              ))}
            </div>
            <div className="gaming-sidebar-footer">
              <span>Web-Panels öffnen im aktiven Tab. Native Seitenleisten-Webviews folgen mit der CEF-Integration.</span>
            </div>
          </aside>
        )}
      </div>

      <footer className="statusbar">
        <div>
          <span className={`status-dot ${gameMode ? "active" : ""}`} />
          {gameMode ? `Game-Modus · ${PROFILE_PRESETS[profile].label}` : "Entwicklungsmodus"}
          {emergencyMode && " · Notfallmodus"}
          {autoGameMode && " · Auto-Erkennung an"}
        </div>
        <span>
          CPU {totalCpu}% · RAM {formatBytes(totalRam)} · ANDROMEDA BROWSER · 0.1.0
        </span>
      </footer>

      {activeModal !== null && (
        <div className="modal-backdrop" onClick={() => setActiveModal(null)}>
          <div
            className={`modal-panel ${activeModal === "game-mode" ? "wide" : ""}`}
            role="dialog"
            aria-modal="true"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="modal-header">
              <div>
                <strong>
                  {activeModal === "game-mode" ? "Game-Mode-Kontrollzentrum" : "Ressourcenmonitor"}
                </strong>
                <span>
                  {activeModal === "game-mode"
                    ? "Opera GX Control · Firefox · Brave Shields"
                    : "Live Metriken · Hot Tab Killer · Tab-Unload"}
                </span>
              </div>
              <button className="modal-close" onClick={() => setActiveModal(null)} aria-label="Schließen">
                <X size={18} />
              </button>
            </div>

            {activeModal === "game-mode" ? (
              <div className="modal-body">
                {/* Performance profile selector */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Activity size={14} />
                    <span>Performance-Profil</span>
                  </div>
                  <div className="profile-selector">
                    {(["low_end", "balanced", "high_end"] as PerformanceProfileKind[]).map((p) => (
                      <button
                        key={p}
                        className={`profile-button ${profile === p ? "selected" : ""}`}
                        onClick={() => applyProfile(p)}
                      >
                        <strong>{PROFILE_PRESETS[p].label}</strong>
                        <span>
                          {PROFILE_PRESETS[p].cpu === 0
                            ? "Unbegrenzt"
                            : `${PROFILE_PRESETS[p].cpu}c · ${PROFILE_PRESETS[p].ramGib}GB`}
                        </span>
                      </button>
                    ))}
                  </div>
                  <p className="control-hint">
                    Profile setzen die Standard-Limiter. Manuelle Regler unten überschreiben das Profil.
                  </p>
                </section>

                {/* CPU limiter */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Cpu size={14} />
                    <span>CPU-Limiter</span>
                    <strong className="control-value">
                      {cpuCores === 0 ? "Unbegrenzt" : `${cpuCores} Kerne`}
                    </strong>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={16}
                    step={1}
                    value={cpuCores}
                    onChange={(e) => setCpuCores(Number(e.target.value))}
                    className="control-slider"
                    aria-label="CPU-Kern-Limit"
                  />
                  <div className="slider-scale">
                    <span>0 (∞)</span><span>4</span><span>8</span><span>12</span><span>16</span>
                  </div>
                </section>

                {/* RAM limiter */}
                <section className="control-section">
                  <div className="control-section-title">
                    <MemoryStick size={14} />
                    <span>RAM-Limiter</span>
                    <strong className="control-value">
                      {ramGib === 0 ? "Unbegrenzt" : `${ramGib} GiB`}
                    </strong>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={16}
                    step={1}
                    value={ramGib}
                    onChange={(e) => setRamGib(Number(e.target.value))}
                    className="control-slider"
                    aria-label="RAM-Limit in GiB"
                  />
                  <div className="slider-scale">
                    <span>0 (∞)</span><span>4</span><span>8</span><span>12</span><span>16</span>
                  </div>
                </section>

                {/* Bandwidth limiter */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Wifi size={14} />
                    <span>Netzwerk-Bandbreite</span>
                    <strong className="control-value">{formatBandwidth(bandwidthMbps)}</strong>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={20}
                    step={1}
                    value={bandwidthMbps}
                    onChange={(e) => setBandwidthMbps(Number(e.target.value))}
                    className="control-slider"
                    aria-label="Bandbreitenlimit in MB/s"
                  />
                  <div className="slider-scale">
                    <span>0 (∞)</span><span>5</span><span>10</span><span>15</span><span>20</span>
                  </div>
                  <p className="control-hint warning">
                    Drosselt nur Browser-Downloads — kein Ping-Versprechen fürs Spiel.
                  </p>
                </section>

                {/* Network profile */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Network size={14} />
                    <span>Netzwerk-Profil</span>
                  </div>
                  <div className="profile-selector small">
                    {([
                      { id: "gaming_priority", label: "Gaming-Prio" },
                      { id: "balanced", label: "Balanced" },
                      { id: "unlimited", label: "Unbegrenzt" }
                    ] as { id: NetworkProfileKind; label: string }[]).map((p) => (
                      <button
                        key={p.id}
                        className={`profile-button small ${networkProfile === p.id ? "selected" : ""}`}
                        onClick={() => setNetworkProfile(p.id)}
                      >
                        {p.label}
                      </button>
                    ))}
                  </div>
                </section>

                {/* Toggles row */}
                <section className="control-section toggles-row">
                  <div className="toggle-row">
                    <div>
                      <strong>Auto-Game-Mode</strong>
                      <span>Erkennt bekannte Spiele automatisch</span>
                    </div>
                    <button
                      className={`toggle ${autoGameMode ? "enabled" : ""}`}
                      onClick={toggleAutoGameMode}
                      aria-label="Auto-Game-Mode umschalten"
                    >
                      <span />
                    </button>
                  </div>
                  <div className="toggle-row">
                    <div>
                      <strong>Notfallmodus</strong>
                      <span>Pausiert alle nicht-geschützten Hintergrund-Tabs</span>
                    </div>
                    <button
                      className={`toggle ${emergencyMode ? "enabled emergency" : ""}`}
                      onClick={toggleEmergencyMode}
                      aria-label="Notfallmodus umschalten"
                    >
                      <span />
                    </button>
                  </div>
                </section>

                {/* Shields per active tab */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Shield size={14} />
                    <span>Brave Shields · aktiver Tab</span>
                  </div>
                  <div className="shield-grid">
                    <ShieldToggle label="Werbung blockieren" active={activeTab.shield.block_ads} onClick={() => toggleShieldFlag("block_ads")} />
                    <ShieldToggle label="Tracker blockieren" active={activeTab.shield.block_trackers} onClick={() => toggleShieldFlag("block_trackers")} />
                    <ShieldToggle label="HTTPS erzwingen" active={activeTab.shield.enforce_https} onClick={() => toggleShieldFlag("enforce_https")} />
                    <ShieldToggle label="Fingerprinting blockieren" active={activeTab.shield.block_fingerprinting} onClick={() => toggleShieldFlag("block_fingerprinting")} />
                  </div>
                </section>
              </div>
            ) : (
              <div className="modal-body">
                {/* Totals */}
                <section className="monitor-totals">
                  <div className="monitor-total">
                    <Cpu size={16} />
                    <div>
                      <span>CPU gesamt</span>
                      <strong>{totalCpu}%</strong>
                    </div>
                  </div>
                  <div className="monitor-total">
                    <MemoryStick size={16} />
                    <div>
                      <span>RAM gesamt</span>
                      <strong>{formatBytes(totalRam)}</strong>
                    </div>
                  </div>
                  <div className="monitor-total">
                    <Gauge size={16} />
                    <div>
                      <span>Aktive Tabs</span>
                      <strong>{tabs.filter((t) => !t.unloaded && !t.paused).length}</strong>
                    </div>
                  </div>
                </section>

                {/* Hot Tab Killer */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Flame size={14} />
                    <span>Hot Tab Killer — Top-Ressourcen-Tabs</span>
                  </div>
                  {hotTabs.length === 0 ? (
                    <p className="empty-state">Keine nicht-geschützten Hintergrund-Tabs zum Pausieren.</p>
                  ) : (
                    <ul className="hot-tab-list">
                      {hotTabs.map((entry) => {
                        const m = entry.metric as TabMetric;
                        return (
                          <li key={entry.tab.id} className="hot-tab-item">
                            <Globe size={14} />
                            <span className="hot-tab-title">{entry.tab.title}</span>
                            <span className="hot-tab-metric cpu">{m.cpuPercent}% CPU</span>
                            <span className="hot-tab-metric ram">{formatBytes(m.ramBytes)}</span>
                            <button className="hot-tab-action" onClick={() => pauseTab(entry.tab.id)} title="Tab pausieren">
                              <Pause size={13} /> Pause
                            </button>
                            <button className="hot-tab-action danger" onClick={() => unloadTab(entry.tab.id)} title="Tab entladen (Firefox)">
                              <X size={13} /> Entladen
                            </button>
                          </li>
                        );
                      })}
                    </ul>
                  )}
                </section>

                {/* Per-tab breakdown */}
                <section className="control-section">
                  <div className="control-section-title">
                    <Activity size={14} />
                    <span>Alle Tabs</span>
                  </div>
                  <ul className="tab-list">
                    {tabs.map((t) => {
                      const m = perTabMetrics.find((x) => x.tabId === t.id);
                      return (
                        <li
                          key={t.id}
                          className={`tab-list-item ${t.id === activeTabId ? "active" : ""} ${t.pinned ? "pinned" : ""} ${t.paused ? "paused" : ""} ${t.unloaded ? "unloaded" : ""}`}
                        >
                          <span className="tab-list-title">{t.title}</span>
                          {t.pinned && <Pin size={11} className="inline-icon" />}
                          {t.paused ? (
                            <span className="tab-list-state paused">Pausiert</span>
                          ) : t.unloaded ? (
                            <span className="tab-list-state unloaded">Entladen</span>
                          ) : (
                            <>
                              <span className="tab-list-metric">{m ? `${m.cpuPercent}% CPU` : "—"}</span>
                              <span className="tab-list-metric">{m ? formatBytes(m.ramBytes) : "—"}</span>
                            </>
                          )}
                          {t.paused ? (
                            <button className="tab-list-action" onClick={() => resumeTab(t.id)} title="Fortsetzen">
                              <Play size={12} />
                            </button>
                          ) : t.unloaded ? (
                            <button className="tab-list-action" onClick={() => restoreTab(t.id)} title="Wiederherstellen">
                              <Play size={12} />
                            </button>
                          ) : (
                            <>
                              <button className="tab-list-action" onClick={() => pauseTab(t.id)} title="Pausieren">
                                <Pause size={12} />
                              </button>
                              <button className="tab-list-action danger" onClick={() => unloadTab(t.id)} title="Entladen">
                                <X size={12} />
                              </button>
                            </>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                </section>
              </div>
            )}
          </div>
        </div>
      )}
    </main>
  );
}

// === Sub-components ===========================================================

function ShieldToggle({ label, active, onClick }: { label: string; active: boolean; onClick: () => void }) {
  return (
    <button className={`shield-toggle ${active ? "active" : ""}`} onClick={onClick}>
      <span className="shield-toggle-dot" />
      <span>{label}</span>
    </button>
  );
}

function SidebarPanelIcon({ iconKind }: { iconKind: string }) {
  const iconMap: Record<string, LucideIcon> = {
    discord: MessageSquare,
    twitch: MessageSquare,
    youtube_music: Music,
    soundcloud: Headphones,
    spotify: Music
  };
  const Icon = iconMap[iconKind] ?? Globe;
  return <Icon size={17} />;
}
