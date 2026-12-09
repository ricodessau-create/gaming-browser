import { useMemo, useState, type FormEvent } from "react";
import {
  Activity,
  ArrowLeft,
  ArrowRight,
  Bookmark,
  Cpu,
  Download,
  Gamepad2,
  Gauge,
  Globe,
  History,
  Home,
  Menu,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Shield,
  Sparkles,
  X,
  Zap
} from "lucide-react";

type BrowserTab = {
  id: number;
  title: string;
  address: string;
  history: string[];
  historyIndex: number;
};

const initialTabs: BrowserTab[] = [
  {
    id: 1,
    title: "Startseite",
    address: "andromeda://start",
    history: ["andromeda://start"],
    historyIndex: 0
  }
];

function getPageTitle(address: string) {
  if (address === "andromeda://start") return "Startseite";

  try {
    return new URL(address).hostname.replace(/^www\./, "");
  } catch {
    return "Suche";
  }
}

function normalizeAddress(value: string) {
  const trimmed = value.trim();

  if (!trimmed) return "andromeda://start";
  if (trimmed.startsWith("andromeda://")) return trimmed;
  if (/^https?:\/\//i.test(trimmed)) return trimmed;

  if (/^[\w-]+\.[a-z]{2,}([/:?#].*)?$/i.test(trimmed)) {
    return `https://${trimmed}`;
  }

  return `https://www.google.com/search?q=${encodeURIComponent(trimmed)}`;
}

export default function App() {
  const [tabs, setTabs] = useState<BrowserTab[]>(initialTabs);
  const [activeTabId, setActiveTabId] = useState(1);
  const [addressInput, setAddressInput] = useState("andromeda://start");
  const [gameMode, setGameMode] = useState(false);
  const [sidebarOpen, setSidebarOpen] = useState(true);

  const activeTab = useMemo(
    () => tabs.find((tab) => tab.id === activeTabId) ?? tabs[0],
    [tabs, activeTabId]
  );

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
    const newTab = {
      id,
      title: "Neuer Tab",
      address: "andromeda://start",
      history: ["andromeda://start"],
      historyIndex: 0
    };

    setTabs((current) => [...current, newTab]);
    setActiveTabId(id);
    setAddressInput("andromeda://start");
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
      setAddressInput("andromeda://start");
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
  }

  function submitAddress(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    navigate(addressInput);
  }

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
          <span className="engine-indicator" />
          <span>Browser-Engine wird vorbereitet</span>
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
          {tabs.map((tab) => (
            <button
              className={`browser-tab ${tab.id === activeTabId ? "active" : ""}`}
              key={tab.id}
              onClick={() => selectTab(tab)}
            >
              <Globe size={14} />
              <span>{tab.title}</span>
              <span
                className="tab-close"
                onClick={(event) => {
                  event.stopPropagation();
                  closeTab(tab.id);
                }}
              >
                <X size={12} />
              </span>
            </button>
          ))}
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
          <button
            className="toolbar-button"
            aria-label="Neu laden"
            onClick={() => navigate(activeTab.address)}
          >
            <RefreshCw size={16} />
          </button>
          <button
            className="toolbar-button"
            aria-label="Startseite"
            onClick={() => navigate("andromeda://start")}
          >
            <Home size={16} />
          </button>
        </div>

        <form className="address-form" onSubmit={submitAddress}>
          <Shield size={15} className="address-security" />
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
          <button className="toolbar-button" aria-label="Lesezeichen">
            <Bookmark size={17} />
          </button>
          <button className="toolbar-button" aria-label="Downloads">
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
              <button className="sidebar-item">
                <Gamepad2 size={17} />
                <span>Gaming Hub</span>
              </button>
              <button className="sidebar-item">
                <Activity size={17} />
                <span>Leistungssteuerung</span>
              </button>
              <button className="sidebar-item">
                <Gauge size={17} />
                <span>Ressourcenmonitor</span>
              </button>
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
            </div>
            <span className="preview-label">DESKTOP PREVIEW</span>
          </div>

          {activeTab.address === "andromeda://start" ? (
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
                    value={addressInput === "andromeda://start" ? "" : addressInput}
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
                      <strong>Performance Mode</strong>
                      <span>Mehr Leistung für dein Spiel</span>
                    </div>
                    <button
                      className={`toggle ${gameMode ? "enabled" : ""}`}
                      onClick={() => setGameMode((enabled) => !enabled)}
                      aria-label="Performance Mode umschalten"
                    >
                      <span />
                    </button>
                  </div>
                  <div className="card-status">
                    <span className={`status-dot ${gameMode ? "active" : ""}`} />
                    {gameMode ? "Gaming-Modus aktiviert" : "Gaming-Modus deaktiviert"}
                  </div>
                </article>

                <article className="dashboard-card">
                  <div className="card-heading">
                    <div className="card-icon blue"><Cpu size={18} /></div>
                    <div>
                      <strong>System Monitor</strong>
                      <span>Hardware-Überwachung</span>
                    </div>
                  </div>
                  <div className="system-placeholder">
                    SYSTEM-ENGINE NOCH NICHT VERBUNDEN
                  </div>
                </article>
              </div>

              <div className="engine-notice">
                <Sparkles size={18} />
                <div>
                  <strong>Andromeda wird aufgebaut</strong>
                  <span>
                    Die Oberfläche steht. Die native Browser-Engine wird als
                    nächster Entwicklungsschritt integriert.
                  </span>
                </div>
              </div>
            </div>
          ) : (
            <div className="engine-placeholder">
              <Globe size={42} />
              <h2>{activeTab.title}</h2>
              <p>{activeTab.address}</p>
              <span>Die native Browser-Engine ist noch nicht verbunden.</span>
            </div>
          )}
        </section>
      </div>

      <footer className="statusbar">
        <div>
          <span className="status-dot" />
          Entwicklungsmodus
        </div>
        <span>ANDROMEDA BROWSER · 0.1.0</span>
      </footer>
    </main>
  );
              }
