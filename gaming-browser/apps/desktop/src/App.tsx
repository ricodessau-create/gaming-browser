import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  Activity,
  ArrowLeft,
  ArrowRight,
  Bookmark,
  Download,
  Gamepad2,
  Gauge,
  Globe,
  History,
  KeyRound,
  Home,
  Menu,
  Moon,
  Pin,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  Volume2,
  VolumeX,
  X,
  Zap,
  Tv,
  Headphones,
  MessageCircle
} from "lucide-react";
import { START_PAGE, type Suggestion, type TabDto } from "./bridge/contract";
import { DownloadsPanel, GamePanel, LibraryPanel, ResourcePanel, SettingsPanel, ShieldIcon, ShieldsPanel } from "./components/panels";
import { PasswordsPanel } from "./components/passwords";
import { listen } from "@tauri-apps/api/event";
import { isTauri, sendCommand } from "./bridge/transport";

const PERMISSION_LABELS: Record<string, string> = {
  cameraEnabled: "die Kamera",
  microphoneEnabled: "das Mikrofon",
  locationEnabled: "deinen Standort",
  notificationsEnabled: "Benachrichtigungen senden",
  clipboardEnabled: "die Zwischenablage lesen"
};
import { useHost } from "./hooks/useHost";
import { usePageViewport } from "./hooks/usePageViewport";

const SIDE_PANELS = [
  { id: "twitch", label: "Twitch", Icon: Tv },
  { id: "discord", label: "Discord", Icon: Headphones },
  { id: "whatsapp", label: "WhatsApp", Icon: MessageCircle }
] as const;

type PanelName = "shields" | "game" | "settings" | "history" | "bookmarks" | "downloads" | "resources" | "passwords";

function isWebUrl(url: string) {
  return url.startsWith("http://") || url.startsWith("https://");
}

/**
 * Die eigene Oberfläche darf nie im Rahmen laufen: Mit `allow-same-origin` und
 * `allow-scripts` könnte sie sonst die Sandbox verlassen.
 */
function canFrame(url: string) {
  try {
    return isWebUrl(url) && new URL(url).origin !== window.location.origin;
  } catch {
    return false;
  }
}

function windowAction(action: "minimize" | "toggleMaximize" | "close") {
  if (!isTauri) return;
  void getCurrentWindow()[action]();
}

function hostOf(url: string) {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

export default function App() {
  const { state, error, send } = useHost();
  const [draftState, setDraftState] = useState<{ tabId: string; text: string } | null>(null);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [panel, setPanel] = useState<PanelName | null>(null);
  const [reloadCount, setReloadCount] = useState(0);
  const addressRef = useRef<HTMLInputElement>(null);
  const [addressFocused, setAddressFocused] = useState(false);
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [selectedSuggestion, setSelectedSuggestion] = useState(-1);
  const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
  usePageViewport(viewport);
  const [sideSlot, setSideSlot] = useState<HTMLDivElement | null>(null);
  usePageViewport(sideSlot, true);

  const tabs = state?.tabs ?? [];
  const activeTab: TabDto | undefined = tabs.find((tab) => tab.isActive) ?? tabs[0];
  const activeId = activeTab?.id;
  // Ein Entwurf gehört zu genau einem Tab und verfällt beim Tabwechsel.
  const draft = draftState && draftState.tabId === activeId ? draftState.text : null;

  // Vorschläge aus Lesezeichen und Verlauf (nur lokal) – erst ab Eingabe, nie für die geladene Adresse.
  const suggestionQuery = addressFocused && draft ? draft.trim() : "";
  useEffect(() => {
    if (!suggestionQuery) {
      setSuggestions([]);
      setSelectedSuggestion(-1);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void sendCommand({ type: "suggest", payload: { query: suggestionQuery } })
        .then((response) => {
          if (cancelled || response.type !== "suggestions") return;
          setSuggestions(response.payload.items);
          setSelectedSuggestion(-1);
        })
        .catch(() => undefined);
    }, 120);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [suggestionQuery]);

  function setDraft(text: string | null) {
    setDraftState(text === null || !activeId ? null : { tabId: activeId, text });
  }

  const [findOpen, setFindOpen] = useState(false);
  const [findText, setFindText] = useState("");
  const findRef = useRef<HTMLInputElement>(null);
  const [permissionAsk, setPermissionAsk] = useState<{ origin: string; key: string } | null>(null);

  // Eine Seite hat Kamera, Mikro, Standort o. Ä. verlangt. Die Anfrage wurde schon abgelehnt;
  // erst nach ausdrücklichem Klick wird die Website-Ausnahme gesetzt und neu geladen.
  useEffect(() => {
    if (!isTauri) return;
    const unlisten = listen<{ origin: string; key: string }>("permission-request", (event) => {
      if (PERMISSION_LABELS[event.payload.key]) setPermissionAsk(event.payload);
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  async function answerPermission(allow: boolean) {
    const ask = permissionAsk;
    setPermissionAsk(null);
    if (!ask) return;
    const response = await sendCommand({ type: "getPrivacyPolicy" });
    if (response.type !== "privacyPolicy") return;
    const current = response.payload.sites[ask.origin] ?? {};
    await sendCommand({
      type: "setSitePrivacyOverrides",
      payload: { url: ask.origin, overrides: { ...current, [ask.key]: allow } }
    });
    if (allow && activeTab) void send({ type: "reload", payload: { tabId: activeTab.id } });
  }

  // Kürzel fängt die Desktop-App nativ ab (auch wenn eine Webseite den Fokus hat) und meldet
  // hier nur, was die Oberfläche selbst tun muss.
  useEffect(() => {
    if (!isTauri) return;
    const unlisten = listen<string>("shortcut", (event) => {
      if (event.payload === "address") {
        window.setTimeout(() => {
          addressRef.current?.focus();
          addressRef.current?.select();
        }, 50);
      } else if (event.payload === "find") {
        setFindOpen(true);
        window.setTimeout(() => findRef.current?.select(), 50);
      } else if (event.payload === "history") {
        setPanel((current) => (current === "history" ? null : "history"));
      }
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  // macOS hat noch kein natives Abfangen: dort wirken die Grundkürzel, solange die
  // Oberfläche den Fokus hat.
  useEffect(() => {
    if (!navigator.userAgent.includes("Mac OS")) return;
    function onKeyDown(event: KeyboardEvent) {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === "t") void send({ type: "createTab", payload: { url: null } });
      else if (key === "w" && activeId) void send({ type: "closeTab", payload: { tabId: activeId } });
      else if (key === "l") addressRef.current?.select();
      else return;
      event.preventDefault();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeId, send]);

  function find(text: string, backwards = false) {
    if (text) void send({ type: "findInPage", payload: { text, backwards } });
  }

  if (!state || !activeTab) {
    return (
      <main className="browser-shell">
        <div className="engine-placeholder">
          <Globe size={42} />
          <h2>{error ? "Kern nicht erreichbar" : "Andromeda startet …"}</h2>
          {error && <p>{error}</p>}
        </div>
      </main>
    );
  }

  const onStartPage = activeTab.url === START_PAGE;
  const addressValue = draft ?? (onStartPage ? "" : activeTab.url);

  function navigate(input: string) {
    if (!activeId) return;
    setDraft(null);
    setSuggestions([]);
    setReloadCount(0);
    void send({ type: "navigate", payload: { tabId: activeId, input } });
  }

  function submitAddress(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    navigate(addressValue);
  }

  function togglePanel(name: PanelName) {
    setPanel((current) => (current === name ? null : name));
  }

  function reload() {
    if (!activeTab || onStartPage) return;
    if (isTauri) {
      void send({ type: "reload", payload: { tabId: activeTab.id } });
      return;
    }
    setReloadCount((count) => count + 1);
  }

  const startAddress = (
    <form className="hero-search" onSubmit={submitAddress}>
      <Search size={20} />
      <input
        value={draft ?? ""}
        onChange={(event) => setDraft(event.target.value)}
        placeholder="Suche im Web oder gib eine Adresse ein ..."
        aria-label="Websuche"
      />
      <button type="submit">
        Los <ArrowRight size={17} />
      </button>
    </form>
  );

  return (
    <main className="browser-shell">
      <header className="titlebar" data-tauri-drag-region>
        <div className="brand-area" data-tauri-drag-region>
          <div className="brand-symbol">
            <span>A</span>
            <div className="brand-orbit" />
          </div>
          <div className="brand-copy">
            <span className="brand-name">ANDROMEDA</span>
            <span className="brand-subtitle">BROWSER</span>
          </div>
        </div>

        <div className="window-caption" data-tauri-drag-region>
          <span className="engine-indicator" />
          <span>{error ?? "Rust-Kern verbunden"}</span>
        </div>

        <div className="window-actions">
          <button className="window-button" aria-label="Minimieren" onClick={() => windowAction("minimize")}>
            <span className="minimize-icon" />
          </button>
          <button className="window-button" aria-label="Maximieren" onClick={() => windowAction("toggleMaximize")}>
            <span className="maximize-icon" />
          </button>
          <button className="window-button close-window" aria-label="Schließen" onClick={() => windowAction("close")}>
            <X size={15} />
          </button>
        </div>
      </header>

      <section className="tabbar">
        <div className="tabs-list">
          {tabs.map((tab) => (
            <button
              className={`browser-tab ${tab.isActive ? "active" : ""} ${tab.isPinned ? "pinned" : ""} ${tab.isSleeping ? "sleeping" : ""}`}
              key={tab.id}
              title={`${tab.title}${tab.isSleeping ? " · Tab schläft und wird beim Öffnen neu geladen" : ""}${tab.isMuted ? " · Stummgeschaltet" : ""}`}
              aria-label={`${tab.title}${tab.isSleeping ? " (schlafender Tab)" : ""}${tab.isMuted ? " (stummgeschaltet)" : ""}`}
              onClick={() => void send({ type: "activateTab", payload: { tabId: tab.id } })}
            >
              {tab.isPinned && <Pin size={13} />}
              {tab.isSleeping && <Moon size={14} className="tab-sleeping-icon" />}
              {!tab.isPinned && !tab.isSleeping && <Globe size={14} />}
              {tab.isMuted && <VolumeX size={14} className="tab-muted-icon" />}
              {!tab.isPinned && <span>{tab.title}</span>}
              {!tab.isPinned && (
                <span
                  className="tab-close"
                  role="button"
                  aria-label={`Tab ${tab.title} schließen`}
                  onClick={(event) => {
                    event.stopPropagation();
                    void send({ type: "closeTab", payload: { tabId: tab.id } });
                  }}
                >
                  <X size={12} />
                </span>
              )}
            </button>
          ))}
          <button
            className="new-tab-button"
            onClick={() => void send({ type: "createTab", payload: {} })}
            aria-label="Neuer Tab"
          >
            <Plus size={17} />
          </button>
        </div>
      </section>

      <section className="navigation-bar">
        <div className="navigation-controls">
          <button
            className="toolbar-button"
            aria-label="Zurück"
            disabled={!activeTab.canGoBack}
            onClick={() => void send({ type: "goBack", payload: { tabId: activeTab.id } })}
          >
            <ArrowLeft size={17} />
          </button>
          <button
            className="toolbar-button"
            aria-label="Vorwärts"
            disabled={!activeTab.canGoForward}
            onClick={() => void send({ type: "goForward", payload: { tabId: activeTab.id } })}
          >
            <ArrowRight size={17} />
          </button>
          <button
            className="toolbar-button"
            aria-label="Neu laden"
            disabled={onStartPage}
            onClick={reload}
          >
            <RefreshCw size={16} className={activeTab.isLoading ? "spin" : ""} />
          </button>
          <button className="toolbar-button" aria-label="Startseite" onClick={() => navigate(START_PAGE)}>
            <Home size={16} />
          </button>
        </div>

        <form className="address-form" onSubmit={submitAddress}>
          <button
            type="button"
            className="address-security"
            aria-label="Shields"
            onClick={() => togglePanel("shields")}
          >
            <ShieldIcon level={state.shieldsLevel} siteEnabled={state.activeSiteShieldsEnabled} />
            {(state.pageBlocked ?? state.blockedCount) > 0 && <span className="count-badge">{state.pageBlocked ?? state.blockedCount}</span>}
          </button>
          <input
            ref={addressRef}
            value={addressValue}
            onChange={(event) => setDraft(event.target.value)}
            onFocus={() => setAddressFocused(true)}
            onBlur={() => setAddressFocused(false)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setDraft(null);
                setSuggestions([]);
              } else if (event.key === "ArrowDown" && suggestions.length > 0) {
                event.preventDefault();
                setSelectedSuggestion((index) => (index + 1) % suggestions.length);
              } else if (event.key === "ArrowUp" && suggestions.length > 0) {
                event.preventDefault();
                setSelectedSuggestion((index) => (index <= 0 ? suggestions.length - 1 : index - 1));
              } else if (event.key === "Enter" && selectedSuggestion >= 0) {
                event.preventDefault();
                navigate(suggestions[selectedSuggestion].url);
              }
            }}
            role="combobox"
            aria-expanded={suggestions.length > 0}
            aria-controls="address-suggestions"
            autoComplete="off"
            placeholder="Suche oder Adresse eingeben"
            aria-label="Adresse oder Suchbegriff"
            spellCheck={false}
          />
          <button type="submit" className="address-search" aria-label="Öffnen">
            <Search size={17} />
          </button>
          {suggestions.length > 0 && (
            <ul className="suggestions" id="address-suggestions" role="listbox">
              {suggestions.map((item, index) => (
                <li key={item.url} role="option" aria-selected={index === selectedSuggestion}>
                  <button
                    type="button"
                    className={`suggestion ${index === selectedSuggestion ? "selected" : ""}`}
                    // mousedown statt click: sonst schließt der Fokusverlust die Liste zuerst.
                    onMouseDown={(event) => {
                      event.preventDefault();
                      navigate(item.url);
                    }}
                  >
                    <span className="suggestion-title">
                      {item.bookmarked ? "★ " : ""}
                      {item.title}
                    </span>
                    <span className="suggestion-url">{item.url}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </form>

        <div className="toolbar-right">
          <button
            className={`toolbar-button ${state.gameModeEnabled ? "active" : ""}`}
            aria-label="Game Mode"
            onClick={() => togglePanel("game")}
          >
            <Gamepad2 size={17} />
          </button>
          <button
            className={`toolbar-button ${state.activeBookmarked ? "active" : ""}`}
            aria-label={state.activeBookmarked ? "Lesezeichen entfernen" : "Lesezeichen setzen"}
            title={state.activeBookmarked ? "Lesezeichen entfernen" : "Lesezeichen setzen"}
            disabled={!activeTab || onStartPage}
            onClick={() => activeTab && void send({ type: "toggleBookmark", payload: { tabId: activeTab.id } })}
          >
            <Bookmark size={17} fill={state.activeBookmarked ? "currentColor" : "none"} />
          </button>
          <button
            className={`toolbar-button ${state.downloads.some((d) => d.status === "inProgress") ? "active" : ""}`}
            aria-label="Downloads"
            title="Downloads"
            onClick={() => togglePanel("downloads")}
          >
            <Download size={17} />
          </button>
          <button className="profile-button" aria-label="Profil">
            A
          </button>
        </div>
      </section>

      <div className="workspace">
        {sidebarOpen && (
          <aside className="sidebar">
            <div className="sidebar-section">
              <span className="sidebar-label">NAVIGATION</span>
              <button className="sidebar-item selected" onClick={() => navigate(START_PAGE)}>
                <Home size={17} />
                <span>Startseite</span>
              </button>
              <button className="sidebar-item" onClick={() => togglePanel("history")}>
                <History size={17} />
                <span>Verlauf</span>
              </button>
              <button className="sidebar-item" onClick={() => togglePanel("bookmarks")}>
                <Bookmark size={17} />
                <span>Lesezeichen</span>
              </button>
              <button className="sidebar-item" onClick={() => togglePanel("passwords")}>
                <KeyRound size={17} />
                <span>Passwörter</span>
              </button>
              <button className="sidebar-item" onClick={() => togglePanel("downloads")}>
                <Download size={17} />
                <span>Downloads</span>
              </button>
            </div>

            <div className="sidebar-section">
              <span className="sidebar-label">GAMING</span>
              <button className="sidebar-item" onClick={() => togglePanel("game")}>
                <Activity size={17} />
                <span>Leistungssteuerung</span>
              </button>
              <button className="sidebar-item" onClick={() => togglePanel("resources")}>
                <Gauge size={17} />
                <span>Ressourcenmonitor</span>
              </button>
            </div>

            {isTauri && (
              <div className="sidebar-section">
                <span className="sidebar-label">CHAT &amp; STREAMS</span>
                {SIDE_PANELS.map(({ id, label, Icon }) => (
                  <button
                    key={id}
                    className={`sidebar-item ${state.sidePanel === id ? "selected" : ""}`}
                    aria-pressed={state.sidePanel === id}
                    onClick={() =>
                      void send({
                        type: "setSidePanel",
                        payload: { panel: state.sidePanel === id ? null : id }
                      })
                    }
                  >
                    <Icon size={17} />
                    <span>{label}</span>
                  </button>
                ))}
              </div>
            )}

            <div className="sidebar-bottom">
              <button className="sidebar-item" onClick={() => togglePanel("settings")}>
                <Settings size={17} />
                <span>Einstellungen</span>
              </button>
              <div className="sidebar-version">ANDROMEDA 0.1.0</div>
            </div>
          </aside>
        )}

        {isTauri && state.sidePanel && (
          <aside className="side-panel">
            <div className="side-panel-heading">
              <strong>{SIDE_PANELS.find((entry) => entry.id === state.sidePanel)?.label}</strong>
              <button
                aria-label="Seitenleiste schließen"
                onClick={() => void send({ type: "setSidePanel", payload: { panel: null } })}
              >
                <X size={14} />
              </button>
            </div>
            <div className="side-slot" ref={setSideSlot} />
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
            </div>
            <div className="page-actions">
              <button
                className={`toolbar-button ${activeTab.isPinned ? "active" : ""}`}
                aria-label={activeTab.isPinned ? "Tab lösen" : "Tab anheften"}
                aria-pressed={activeTab.isPinned}
                onClick={() =>
                  void send({
                    type: "setPinned",
                    payload: { tabId: activeTab.id, pinned: !activeTab.isPinned }
                  })
                }
              >
                <Pin size={16} />
              </button>
              <button
                className={`toolbar-button ${activeTab.isMuted ? "active" : ""}`}
                aria-label={activeTab.isMuted ? "Ton einschalten" : "Tab stummschalten"}
                aria-pressed={activeTab.isMuted}
                onClick={() =>
                  void send({
                    type: "setMuted",
                    payload: { tabId: activeTab.id, muted: !activeTab.isMuted }
                  })
                }
              >
                {activeTab.isMuted ? <VolumeX size={16} /> : <Volume2 size={16} />}
              </button>
            </div>
          </div>

          {permissionAsk && (
            <div className="permission-bar" role="alertdialog" aria-label="Berechtigung">
              <span>
                <strong>{permissionAsk.origin.replace(/^https?:\/\//, "")}</strong> möchte{" "}
                {PERMISSION_LABELS[permissionAsk.key]} nutzen. Die Anfrage wurde vorerst abgelehnt.
              </span>
              <button type="button" onClick={() => void answerPermission(true)}>
                Erlauben und neu laden
              </button>
              <button type="button" onClick={() => void answerPermission(false)}>
                Nie erlauben
              </button>
              <button type="button" aria-label="Schließen" onClick={() => setPermissionAsk(null)}>
                ✕
              </button>
            </div>
          )}

          {findOpen && (
            <form
              className="find-bar"
              onSubmit={(event) => {
                event.preventDefault();
                find(findText);
              }}
            >
              <input
                ref={findRef}
                value={findText}
                aria-label="Auf der Seite suchen"
                placeholder="Auf der Seite suchen …"
                onChange={(event) => setFindText(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Escape") setFindOpen(false);
                  if (event.key === "Enter" && event.shiftKey) {
                    event.preventDefault();
                    find(findText, true);
                  }
                }}
              />
              <button type="submit">Weiter</button>
              <button type="button" onClick={() => find(findText, true)}>
                Zurück
              </button>
              <button type="button" aria-label="Suche schließen" onClick={() => setFindOpen(false)}>
                ✕
              </button>
            </form>
          )}

          {panel && (
            <div className="panel-overlay">
              {panel === "shields" && <ShieldsPanel state={state} send={send} />}
              {panel === "game" && <GamePanel state={state} send={send} />}
              {panel === "resources" && <ResourcePanel state={state} send={send} />}
              {panel === "settings" && <SettingsPanel state={state} send={send} />}
              {panel === "passwords" && <PasswordsPanel state={state} />}
              {panel === "downloads" && <DownloadsPanel state={state} send={send} />}
              {(panel === "history" || panel === "bookmarks") && (
                <LibraryPanel kind={panel} state={state} send={send} />
              )}
            </div>
          )}

          {onStartPage ? (
            <div className="start-page">
              <div className="hero-glow" />
              <div className="hero-content">
                <div className="hero-eyebrow">
                  <Sparkles size={14} />
                  <span>SURFE. SPIELE. GEWINNE.</span>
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

                <h1>
                  Dein Browser.
                  <br />
                  Dein Universum.
                </h1>
                <p className="hero-description">
                  Entwickelt für Geschwindigkeit. Optimiert fürs Gaming.
                  Bereit für dein nächstes Level.
                </p>

                {startAddress}

                <div className="quick-links">
                  <button onClick={() => navigate("https://www.youtube.com")}>YouTube</button>
                  <button onClick={() => navigate("https://www.twitch.tv")}>Twitch</button>
                  <button onClick={() => navigate("https://store.steampowered.com")}>Steam</button>
                  <button onClick={() => navigate("https://poki.com")}>Poki</button>
                </div>
              </div>

              <div className="dashboard-grid">
                <article className="dashboard-card">
                  <div className="card-heading">
                    <div className="card-icon purple">
                      <Zap size={18} />
                    </div>
                    <div>
                      <strong>Game Mode</strong>
                      <span>Mehr Leistung für dein Spiel</span>
                    </div>
                    <button
                      className={`toggle ${state.gameModeEnabled ? "enabled" : ""}`}
                      role="switch"
                      aria-checked={state.gameModeEnabled}
                      onClick={() =>
                        void send({ type: "setGameMode", payload: { enabled: !state.gameModeEnabled } })
                      }
                      aria-label="Game Mode umschalten"
                    >
                      <span />
                    </button>
                  </div>
                  <div className="card-status">
                    <span className={`status-dot ${state.gameModeEnabled ? "active" : ""}`} />
                    {state.gameModeEnabled ? "Game Mode aktiviert" : "Game Mode deaktiviert"}
                  </div>
                </article>

                <article className="dashboard-card">
                  <div className="card-heading">
                    <div className="card-icon blue">
                      <ShieldIcon level={state.shieldsLevel} siteEnabled={null} />
                    </div>
                    <div>
                      <strong>Shields</strong>
                      <span>Werbung und Tracker blockieren</span>
                    </div>
                  </div>
                  <div className="card-status">
                    <span className={`status-dot ${state.shieldsLevel === "off" ? "" : "active"}`} />
                    {state.shieldsLevel === "off"
                      ? "Shields aus"
                      : `Shields ${state.shieldsLevel === "strict" ? "strikt" : "Standard"}${state.blockedCount > 0 ? ` · ${state.blockedCount} blockiert` : ""}`}
                  </div>
                </article>
              </div>
            </div>
          ) : isTauri && isWebUrl(activeTab.url) ? (
            // Hier liegt die native Webview der Desktop-App; bei offenem Panel bleibt rechts Platz.
            <div
              className="page-viewport"
              ref={setViewport}
              style={{
                marginRight: panel ? 316 : 0,
                // Die native Webview liegt über der UI: bei offener Vorschlagsliste Platz lassen.
                marginTop: suggestions.length > 0 ? suggestions.length * 46 + 8 : 0,
              }}
            />
          ) : canFrame(activeTab.url) ? (
            <div className="page-frame">
              <iframe
                key={`${activeTab.id}-${activeTab.url}-${reloadCount}`}
                title={activeTab.title}
                src={activeTab.url}
                sandbox="allow-scripts allow-forms allow-same-origin allow-popups"
                referrerPolicy="no-referrer"
                onLoad={() =>
                  void send({
                    type: "finishLoading",
                    payload: { tabId: activeTab.id, title: hostOf(activeTab.url), success: true }
                  })
                }
              />
              <div className="frame-hint">
                Vorschau im eingebetteten Rahmen – viele Seiten verbieten das. Die native
                Webview (inkl. Shields) folgt.
              </div>
            </div>
          ) : (
            <div className="engine-placeholder">
              <Globe size={42} />
              <h2>{activeTab.title}</h2>
              <p>{activeTab.url}</p>
              <span>
                {isWebUrl(activeTab.url)
                  ? "Aus Sicherheitsgründen nicht im Vorschaurahmen darstellbar."
                  : "Diese interne Seite gibt es noch nicht."}
              </span>
            </div>
          )}
        </section>
      </div>

      <footer className="statusbar">
        <div>
          <span className={`status-dot ${error ? "" : "active"}`} />
          Entwicklungsmodus
        </div>
        <span>ANDROMEDA BROWSER · 0.1.0</span>
      </footer>
    </main>
  );
}
