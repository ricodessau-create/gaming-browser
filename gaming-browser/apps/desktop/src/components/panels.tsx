import { useEffect, useState } from "react";
import { groupByDay, groupByFolder, matchesQuery, type Group } from "../lib/groupHistory";
import { AlertTriangle, Bookmark, Download, FolderOpen, History, Trash2, X } from "lucide-react";
import { Cpu, Gamepad2, MemoryStick, Shield, ShieldAlert, ShieldCheck, ShieldOff } from "lucide-react";
import type { BookmarkItem, Command, HistoryItem, PrivacyPolicy, PrivacySettings, SearchEngine, ShieldsLevel, StateDto } from "../bridge/contract";
import { sendCommand } from "../bridge/transport";
import { currentTheme, setSounds, setTheme, soundsEnabled, THEMES, type ThemeId } from "../lib/look";

type PanelProps = {
  state: StateDto;
  send: (command: Command) => Promise<void>;
};

const SHIELD_LEVELS: Array<{ level: ShieldsLevel; label: string }> = [
  { level: "off", label: "Aus" },
  { level: "standard", label: "Standard" },
  { level: "strict", label: "Strikt" }
];

const LEVEL_HELP: Record<ShieldsLevel, string> = {
  off: "Es wird nichts blockiert.",
  standard: "Blockiert bekannte Werbe- und Tracking-Dienste.",
  strict: "Zusätzlich: Skripte und Frames von Drittanbietern."
};

export function ShieldsPanel({ state, send }: PanelProps) {
  const siteEnabled = state.activeSiteShieldsEnabled;

  return (
    <div className="panel">
      <div className="panel-heading">
        <Shield size={18} />
        <strong>Shields</strong>
        <span className="panel-counter">
          {state.pageBlocked !== null
            ? `${state.pageBlocked} auf dieser Seite blockiert`
            : state.blockedCount > 0 ? `${state.blockedCount} blockiert` : "Schutz aktiv"}
        </span>
      </div>

      <div className="segmented" role="radiogroup" aria-label="Shields-Stufe">
        {SHIELD_LEVELS.map(({ level, label }) => (
          <button
            key={level}
            role="radio"
            aria-checked={state.shieldsLevel === level}
            className={state.shieldsLevel === level ? "selected" : ""}
            onClick={() => void send({ type: "setShieldsLevel", payload: { level } })}
          >
            {label}
          </button>
        ))}
      </div>
      <p className="panel-help">{LEVEL_HELP[state.shieldsLevel]}</p>
      <small>
        Sperrliste: {state.blocklistEntries.toLocaleString("de-DE")} Domains, wird wöchentlich
        aktualisiert.
      </small>

      {state.activeHost !== null && siteEnabled !== null && (
        <label className="panel-row">
          <span>
            Shields für <strong>{state.activeHost}</strong>
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={siteEnabled}
            className={`toggle ${siteEnabled ? "enabled" : ""}`}
            onClick={() =>
              void send({
                type: "setSiteShields",
                payload: { host: state.activeHost ?? "", enabled: !siteEnabled }
              })
            }
          >
            <span />
          </button>
        </label>
      )}
    </div>
  );
}

export function GamePanel({ state, send }: PanelProps) {
  const enabled = state.gameModeEnabled;

  return (
    <div className="panel">
      <div className="panel-heading">
        <Gamepad2 size={18} />
        <strong>Game Mode</strong>
        <button
          type="button"
          role="switch"
          aria-checked={enabled}
          aria-label="Game Mode umschalten"
          className={`toggle ${enabled ? "enabled" : ""}`}
          onClick={() => void send({ type: "setGameMode", payload: { enabled: !enabled } })}
        >
          <span />
        </button>
      </div>

      <p className="panel-help">
        {enabled
          ? "Aktiv: Hintergrund-Tabs werden begrenzt und schlafen früher."
          : "Schaltet sich auf bekannten Spieleseiten automatisch ein."}
      </p>

      <p className="panel-help">
        Das Speicherlimit stellst du im Ressourcenmonitor ein. CPU- und Netzwerk-Limit sind noch
        nicht verfügbar.
      </p>
    </div>
  );
}

const RAM_LIMITS = [512, 1024, 2048, 3072, 4096, 6144, 8192];

/** Die hungrigsten Tabs zuerst; ein Klick schließt. */
function HotTabs({ state, send }: PanelProps) {
  const measured = state.tabs.some((tab) => tab.heapMb !== null);
  const tabs = [...state.tabs].sort(
    (a, b) => (b.cpuPercent ?? -1) - (a.cpuPercent ?? -1) || (b.heapMb ?? -1) - (a.heapMb ?? -1)
  );

  return (
    <div className="panel-field">
      <span>Hot Tabs</span>
      {tabs.map((tab) => (
        <div className="hot-tab" key={tab.id}>
          <span title={tab.url}>{tab.title}</span>
          <small>
            {tab.isSleeping
              ? "schläft"
              : tab.heapMb !== null
                ? `CPU ${tab.cpuPercent} % · JS ${tab.heapMb} MB`
                : "–"}
          </small>
          <button
            aria-label={`${tab.title} schließen`}
            onClick={() => void send({ type: "closeTab", payload: { tabId: tab.id } })}
          >
            <X size={14} />
          </button>
        </div>
      ))}
      <p className="panel-help">
        {measured
          ? "Gemessen werden Rechenzeit und JavaScript-Speicher je Seite, ohne Grafik und Videos."
          : "Die Messung je Tab gibt es bisher nur unter Windows."}
      </p>
    </div>
  );
}

export function ResourcePanel({ state, send }: PanelProps) {
  const sleeping = state.tabs.filter((tab) => tab.isSleeping).length;
  const over =
    state.ramLimitMb !== null && state.memoryMb !== null && state.memoryMb > state.ramLimitMb;

  return (
    <div className="panel">
      <div className="panel-heading">
        <MemoryStick size={18} />
        <strong>Ressourcenmonitor</strong>
      </div>

      <div className="limit-grid">
        <div className="limit">
          <MemoryStick size={16} />
          <span>Speicher</span>
          <strong>{state.memoryMb === null ? "–" : `${state.memoryMb} MB`}</strong>
        </div>
        <div className="limit">
          <Cpu size={16} />
          <span>Schlafende Tabs</span>
          <strong>
            {sleeping} / {state.tabs.length}
          </strong>
        </div>
      </div>

      <HotTabs state={state} send={send} />

      <label className="panel-field">
        <span>RAM-Limit</span>
        <select
          value={state.ramLimitMb ?? ""}
          onChange={(event) =>
            void send({
              type: "setRamLimit",
              payload: { mb: event.target.value ? Number(event.target.value) : null }
            })
          }
        >
          <option value="">Aus</option>
          {RAM_LIMITS.map((mb) => (
            <option key={mb} value={mb}>
              {mb < 1024 ? `${mb} MB` : `${mb / 1024} GB`}
            </option>
          ))}
        </select>
      </label>

      <p className="panel-help">
        Über dem Limit schlafen die am längsten ungenutzten Tabs nacheinander ein. Aktive,
        angeheftete, Spiele- und Ton-Tabs bleiben wach, deshalb kann der Verbrauch darüber liegen.
        Eingaben in schlafenden Tabs gehen verloren.
      </p>
      {over && <small role="status">Aktuell über dem Limit.</small>}

      <label className="panel-field">
        <span>CPU-Limit</span>
        <select
          disabled={!state.limitersAvailable}
          value={state.cpuLimitPercent ?? ""}
          onChange={(event) =>
            void send({
              type: "setCpuLimit",
              payload: { percent: event.target.value ? Number(event.target.value) : null }
            })
          }
        >
          <option value="">Aus</option>
          {[75, 50, 35, 25].map((percent) => (
            <option key={percent} value={percent}>
              {percent} %
            </option>
          ))}
        </select>
      </label>

      <label className="panel-field">
        <span>Netzwerk-Limit je Seite</span>
        <select
          disabled={!state.limitersAvailable}
          value={state.networkLimitMbit ?? ""}
          onChange={(event) =>
            void send({
              type: "setNetworkLimit",
              payload: { mbit: event.target.value ? Number(event.target.value) : null }
            })
          }
        >
          <option value="">Aus</option>
          {[50, 20, 10, 5, 2].map((mbit) => (
            <option key={mbit} value={mbit}>
              {mbit} Mbit/s
            </option>
          ))}
        </select>
      </label>

      <p className="panel-help">
        {state.limitersAvailable
          ? "Bremst die Webseiten, damit dein Spiel mehr Luft hat. Grafikkarte, Videodekodierung und Datei-Downloads werden davon möglicherweise nicht erfasst."
          : "CPU- und Netzwerk-Limit gibt es bisher nur unter Windows."}
      </p>
    </div>
  );
}

const ENGINES: Array<{ engine: SearchEngine; label: string }> = [
  { engine: "duckDuckGo", label: "DuckDuckGo" },
  { engine: "brave", label: "Brave Search" },
  { engine: "google", label: "Google" },
  { engine: "bing", label: "Bing" }
];

const PRIVACY_CONTROLS: Array<{ key: keyof PrivacySettings; label: string; detail: string }> = [
  { key: "javascriptEnabled", label: "JavaScript", detail: "Erforderlich für viele moderne Websites." },
  { key: "cookiesEnabled", label: "Cookies", detail: "Anmeldung und Website-Einstellungen." },
  { key: "thirdPartyCookiesEnabled", label: "Drittanbieter-Cookies", detail: "Cookies über Website-Grenzen hinweg." },
  { key: "imagesEnabled", label: "Bilder", detail: "Bilder auf Websites laden." },
  { key: "popupsEnabled", label: "Pop-ups", detail: "Zusätzliche Fenster und Dialoge." },
  { key: "autoplayEnabled", label: "Automatische Wiedergabe", detail: "Medien ohne vorherige Aktion starten." },
  { key: "clipboardEnabled", label: "Zwischenablage", detail: "Websites Zugriff auf Kopieren und Einfügen erlauben." },
  { key: "webrtcEnabled", label: "WebRTC", detail: "Direkte Echtzeitverbindungen ermöglichen." },
  { key: "fingerprintingProtection", label: "Fingerprinting-Schutz", detail: "Techniken zur Wiedererkennung erschweren." },
  { key: "cameraEnabled", label: "Kamera", detail: "Kamera-Zugriff durch Websites." },
  { key: "microphoneEnabled", label: "Mikrofon", detail: "Mikrofon-Zugriff durch Websites." },
  { key: "locationEnabled", label: "Standort", detail: "Standortfreigabe durch Websites." },
  { key: "notificationsEnabled", label: "Benachrichtigungen", detail: "Website-Benachrichtigungen erlauben." },
  { key: "automaticDownloadsEnabled", label: "Automatische Downloads", detail: "Mehrere Downloads kurz hintereinander zulassen." },
  { key: "adBlockingEnabled", label: "Werbeblocker", detail: "Werbenetzwerke und Anzeigen blockieren." },
  { key: "trackerBlockingEnabled", label: "Tracker-Schutz", detail: "Bekannte Tracking-Dienste blockieren." },
  { key: "youtubeFilteringEnabled", label: "YouTube-Filter", detail: "Überspringt Videowerbung; keine Garantie gegen jede Werbung." }
];

function LookSettings() {
  const [theme, setThemeState] = useState<ThemeId>(currentTheme);
  const [sounds, setSoundsState] = useState(soundsEnabled);

  return (
    <>
      <label className="panel-field">
        <span>Farbthema</span>
        <select
          value={theme}
          onChange={(event) => {
            const next = event.target.value as ThemeId;
            setTheme(next);
            setThemeState(next);
          }}
        >
          {THEMES.map((entry) => (
            <option key={entry.id} value={entry.id}>
              {entry.label}
            </option>
          ))}
        </select>
      </label>
      <label className="panel-field">
        <span>Klick-Sounds</span>
        <select
          value={sounds ? "on" : "off"}
          onChange={(event) => {
            const next = event.target.value === "on";
            setSounds(next);
            setSoundsState(next);
          }}
        >
          <option value="off">Aus</option>
          <option value="on">An</option>
        </select>
      </label>
    </>
  );
}

function Cleanup({ send }: Pick<PanelProps, "send">) {
  const [done, setDone] = useState("");

  return (
    <div className="cleanup">
      <strong>Aufräumen</strong>
      <button
        className="panel-button"
        onClick={() => {
          void send({ type: "clearCache" });
          setDone("Zwischenspeicher wird geleert.");
        }}
      >
        Zwischenspeicher leeren
      </button>
      <button
        className="panel-button"
        onClick={() => {
          void send({ type: "pruneHistory", payload: { days: 30 } });
          setDone("Verlauf älter als 30 Tage gelöscht.");
        }}
      >
        Alten Verlauf löschen (älter als 30 Tage)
      </button>
      <p className="panel-help">Anmeldungen und Lesezeichen bleiben erhalten.</p>
      {done && <small role="status">{done}</small>}
    </div>
  );
}

export function SettingsPanel({ state, send }: PanelProps) {
  const [privacy, setPrivacy] = useState<PrivacyPolicy | null>(null);
  const [privacyError, setPrivacyError] = useState<string | null>(null);
  const [savingPrivacy, setSavingPrivacy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void sendCommand({ type: "getPrivacyPolicy" })
      .then((response) => {
        if (cancelled) return;
        if (response.type === "privacyPolicy") {
          setPrivacy(response.payload);
          setPrivacyError(null);
        } else if (response.type === "error") {
          setPrivacyError(response.payload.message);
        }
      })
      .catch(() => {
        if (!cancelled) setPrivacyError("Datenschutzeinstellungen konnten nicht geladen werden.");
      });
    return () => { cancelled = true; };
  }, []);

  async function savePrivacy(command: Command) {
    if (savingPrivacy) return;
    setSavingPrivacy(true);
    setPrivacyError(null);
    try {
      const response = await sendCommand(command);
      if (response.type === "privacyPolicy") setPrivacy(response.payload);
      else if (response.type === "error") setPrivacyError(response.payload.message);
    } catch {
      setPrivacyError("Änderung konnte nicht gespeichert werden.");
    } finally {
      setSavingPrivacy(false);
    }
  }

  const activeUrl = state.tabs.find((tab) => tab.isActive)?.url ?? "";
  const origin = /^https?:\/\//i.test(activeUrl) ? new URL(activeUrl).origin : null;
  const overrides: Partial<Record<keyof PrivacySettings, boolean | null>> =
    (origin && privacy?.sites[origin]) || {};
  const unavailable = new Set(state.unavailablePrivacy);

  function setSiteOverride(key: keyof PrivacySettings, choice: string) {
    const next = { ...overrides, [key]: choice === "default" ? null : choice === "allow" };
    void savePrivacy({
      type: "setSitePrivacyOverrides",
      payload: { url: activeUrl, overrides: next }
    });
  }

  return (
    <div className="panel">
      <div className="panel-heading">
        <strong>Einstellungen</strong>
      </div>

      <LookSettings />
      <Cleanup send={send} />

      <label className="panel-field">
        <span>Suchmaschine</span>
        <select
          value={state.searchEngine}
          onChange={(event) =>
            void send({
              type: "setSearchEngine",
              payload: { engine: event.target.value as SearchEngine }
            })
          }
        >
          {ENGINES.map(({ engine, label }) => (
            <option key={engine} value={engine}>
              {label}
            </option>
          ))}
        </select>
      </label>

      <div className="panel-field">
        <span>Privatmodus</span>
        <button
          className={`toggle ${state.privateMode ? "enabled" : ""}`}
          role="switch"
          aria-checked={state.privateMode}
          aria-label="Privatmodus umschalten"
          onClick={() => void send({ type: "setPrivateMode", payload: { enabled: !state.privateMode } })}
        >
          <span />
        </button>
        <small>
          {state.privateMode
            ? "Aktiv: nichts wird gespeichert. Beim Ausschalten sind die privaten Tabs weg."
            : "Aus: Die Sitzung wird lokal gesichert (nur für dich lesbar)."}
        </small>
      </div>

      <section className="privacy-settings" aria-labelledby="privacy-settings-title">
        <div className="panel-heading">
          <strong id="privacy-settings-title">Datenschutz & Website-Inhalte</strong>
        </div>
        <p className="panel-help">
          Änderungen laden offene Seiten neu. Mit „Noch nicht verfügbar“ markierte Schalter haben
          auf diesem System keine Wirkung. Kamera, Mikrofon und Standort gibt es nur für
          ausdrücklich freigegebene Websites.
        </p>
        {privacyError && <small role="alert">{privacyError}</small>}
        {!privacy && !privacyError && <small>Datenschutzrichtlinie wird geladen …</small>}
        {privacy && (
          <div className="privacy-control-list">
            {PRIVACY_CONTROLS.map(({ key, label, detail }) => (
              <label className="panel-row privacy-control" key={key}>
                <span>
                  <strong>{label}</strong>
                  <small>{unavailable.has(key) ? "Noch nicht verfügbar." : detail}</small>
                </span>
                <button
                  type="button"
                  role="switch"
                  aria-label={label}
                  aria-checked={!unavailable.has(key) && privacy.global[key]}
                  disabled={savingPrivacy || state.privateMode || unavailable.has(key)}
                  className={`toggle ${!unavailable.has(key) && privacy.global[key] ? "enabled" : ""}`}
                  onClick={() =>
                    void savePrivacy({
                      type: "setGlobalPrivacySettings",
                      payload: { settings: { ...privacy.global, [key]: !privacy.global[key] } }
                    })
                  }
                >
                  <span />
                </button>
              </label>
            ))}
          </div>
        )}
        {privacy && origin && (
          <details className="privacy-site">
            <summary>Ausnahmen für {origin}</summary>
            {PRIVACY_CONTROLS.filter(({ key }) => !unavailable.has(key)).map(({ key, label }) => (
              <label className="panel-field" key={key}>
                <span>{label}</span>
                <select
                  value={overrides[key] == null ? "default" : overrides[key] ? "allow" : "block"}
                  disabled={savingPrivacy || state.privateMode}
                  onChange={(event) => setSiteOverride(key, event.target.value)}
                >
                  <option value="default">Standard</option>
                  <option value="allow">Ein</option>
                  <option value="block">Aus</option>
                </select>
              </label>
            ))}
          </details>
        )}
        {state.privateMode && (
          <small>Im Privatmodus sind dauerhafte Änderungen an diesen Einstellungen gesperrt.</small>
        )}
        {savingPrivacy && <small role="status">Speichere …</small>}
      </section>

      <ClearDataButton send={send} />
    </div>
  );
}

function ClearDataButton({ send }: Pick<PanelProps, "send">) {
  const [confirming, setConfirming] = useState(false);
  return (
    <div className="panel-field">
      <span>Browserdaten</span>
      <button
        className={`panel-button ${confirming ? "danger" : ""}`}
        onClick={() => {
          if (!confirming) {
            setConfirming(true);
            return;
          }
          setConfirming(false);
          void send({ type: "clearBrowsingData" });
        }}
        onBlur={() => setConfirming(false)}
      >
        {confirming ? "Wirklich löschen?" : "Alles löschen"}
      </button>
      <small>Löscht Tabs, Verlauf, Cookies, Cache und die gespeicherte Sitzung.</small>
    </div>
  );
}

/** Verlauf und Lesezeichen: Liste aus dem Host, Klick öffnet die Seite im aktiven Tab. */
export function LibraryPanel({ kind, state, send }: PanelProps & { kind: "history" | "bookmarks" }) {
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [bookmarks, setBookmarks] = useState<BookmarkItem[]>([]);

  useEffect(() => {
    let cancelled = false;
    void sendCommand({ type: "getLibrary" })
      .then((response) => {
        if (cancelled || response.type !== "library") return;
        setHistory(response.payload.history);
        setBookmarks(response.payload.bookmarks);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [state.libraryRevision]);

  const open = (url: string) => {
    if (!state.activeTabId) return;
    void send({ type: "navigate", payload: { tabId: state.activeTabId, input: url } });
  };

  const isHistory = kind === "history";
  const [query, setQuery] = useState("");
  const filteredHistory = history.filter((item) => matchesQuery(item, query)).slice(0, 200);
  const filteredBookmarks = bookmarks.filter((item) => matchesQuery(item, query));
  const items = isHistory ? filteredHistory : filteredBookmarks;
  const groups: Group<HistoryItem | BookmarkItem>[] = isHistory
    ? groupByDay(filteredHistory, Math.floor(Date.now() / 1000))
    : groupByFolder(filteredBookmarks);
  const folderNames = [...new Set(bookmarks.map((item) => item.folder).filter((f): f is string => !!f))];
  const [exportMessage, setExportMessage] = useState<string | null>(null);
  const exportBookmarks = () => {
    setExportMessage(null);
    void sendCommand({ type: "exportBookmarks" })
      .then((response) =>
        setExportMessage(
          response.type === "error" ? response.payload.message : "Als bookmarks.html im Download-Ordner gespeichert."
        )
      )
      .catch(() => setExportMessage("Export fehlgeschlagen."));
  };
  const importBookmarks = (file: File | undefined) => {
    if (!file) return;
    setExportMessage(null);
    if (file.size > 5 * 1024 * 1024) {
      setExportMessage("Datei ist zu groß (max. 5 MB).");
      return;
    }
    void file
      .text()
      .then((html) => sendCommand({ type: "importBookmarks", payload: { html } }))
      .then((response) =>
        setExportMessage(
          response.type === "imported"
            ? `${response.payload.added} importiert, ${response.payload.skipped} übersprungen.`
            : response.type === "error"
              ? response.payload.message
              : "Import fehlgeschlagen."
        )
      )
      .catch(() => setExportMessage("Import fehlgeschlagen."));
  };
  const [syncPhrase, setSyncPhrase] = useState("");
  const syncExport = () => {
    setExportMessage(null);
    void sendCommand({ type: "exportSync", payload: { passphrase: syncPhrase } })
      .then((response) =>
        setExportMessage(
          response.type === "error" ? response.payload.message : "Als andromeda-sync.andsync im Download-Ordner gespeichert."
        )
      )
      .catch(() => setExportMessage("Export fehlgeschlagen."));
  };
  const syncImport = (file: File | undefined) => {
    if (!file) return;
    setExportMessage(null);
    if (file.size > 10 * 1024 * 1024) {
      setExportMessage("Datei ist zu groß.");
      return;
    }
    void file
      .text()
      .then((data) => sendCommand({ type: "importSync", payload: { data, passphrase: syncPhrase } }))
      .then((response) =>
        setExportMessage(
          response.type === "imported"
            ? `${response.payload.added} hinzugefügt, ${response.payload.skipped} übersprungen.`
            : response.type === "error"
              ? response.payload.message
              : "Import fehlgeschlagen."
        )
      )
      .catch(() => setExportMessage("Import fehlgeschlagen."));
  };
  const [editingId, setEditingId] = useState<string | null>(null);
  const [folderDraft, setFolderDraft] = useState("");
  const startFolderEdit = (id: string) => {
    setEditingId(id);
    setFolderDraft(bookmarks.find((item) => item.id === id)?.folder ?? "");
  };
  const saveFolder = (id: string) => {
    setEditingId(null);
    void send({ type: "setBookmarkFolder", payload: { id, folder: folderDraft.trim() === "" ? null : folderDraft } });
  };
  const hasAny = isHistory ? history.length > 0 : bookmarks.length > 0;

  return (
    <div className="panel">
      <div className="panel-heading">
        {isHistory ? <History size={16} /> : <Bookmark size={16} />}
        <strong>{isHistory ? "Verlauf" : "Lesezeichen"}</strong>
        {!isHistory && (
          <label className="panel-button">
            <FolderOpen size={13} /> HTML-Import
            <input
              type="file"
              accept=".html,.htm,text/html"
              hidden
              onChange={(event) => {
                importBookmarks(event.target.files?.[0]);
                event.target.value = "";
              }}
            />
          </label>
        )}
        {!isHistory && bookmarks.length > 0 && (
          <button className="panel-button" onClick={exportBookmarks}>
            <Download size={13} /> HTML-Export
          </button>
        )}
        {isHistory && history.length > 0 && (
          <button className="panel-button" onClick={() => void send({ type: "clearHistory" })}>
            <Trash2 size={13} /> Leeren
          </button>
        )}
      </div>
      {state.privateMode && isHistory && (
        <small>Privatmodus aktiv: neue Seiten werden nicht im Verlauf gespeichert.</small>
      )}
      {!isHistory && (
        <details className="sync-box">
          <summary>Sync-Datei (verschlüsselt)</summary>
          <input
            className="library-search"
            type="password"
            autoComplete="off"
            placeholder="Passphrase (mind. 8 Zeichen)"
            aria-label="Passphrase für die Sync-Datei"
            value={syncPhrase}
            onChange={(event) => setSyncPhrase(event.target.value)}
          />
          <div className="sync-actions">
            <button type="button" className="panel-button" onClick={syncExport}>
              Speichern
            </button>
            <label className="panel-button">
              Laden
              <input
                type="file"
                accept=".andsync,text/plain"
                hidden
                onChange={(event) => {
                  syncImport(event.target.files?.[0]);
                  event.target.value = "";
                }}
              />
            </label>
          </div>
          <small>Enthält nur Lesezeichen. Ohne die Passphrase ist die Datei unlesbar – sie wird nirgends gespeichert.</small>
        </details>
      )}
      {exportMessage && <small role="status">{exportMessage}</small>}
      {hasAny && (
        <input
          className="library-search"
          type="search"
          placeholder={isHistory ? "Verlauf durchsuchen" : "Lesezeichen durchsuchen"}
          aria-label="Suchen"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      )}
      {items.length === 0 && (
        <small>
          {hasAny
            ? "Keine Treffer."
            : isHistory
              ? "Noch keine besuchten Seiten."
              : "Noch keine Lesezeichen. Stern in der Adressleiste setzen."}
        </small>
      )}
      {groups.map((group) => (
      <div key={group.label || "all"}>
      {group.label && <small className="library-group">{group.label}</small>}
      <ul className="library-list">
        {group.items.map((item) => (
          <li key={item.id}>
            <button className="library-link" onClick={() => open(item.url)} title={item.url}>
              <span className="library-title">{item.title}</span>
              <span className="library-url">{item.url}</span>
            </button>
            {!isHistory && (
              <button
                className="library-remove"
                aria-label="In Ordner legen"
                title={`Ordner${folderNames.length ? ` (vorhanden: ${folderNames.join(", ")})` : ""}`}
                onClick={() => startFolderEdit(item.id)}
              >
                <FolderOpen size={14} />
              </button>
            )}
            <button
              className="library-remove"
              aria-label="Entfernen"
              onClick={() =>
                void send(
                  isHistory
                    ? { type: "removeHistoryEntry", payload: { id: item.id } }
                    : { type: "removeBookmark", payload: { id: item.id } }
                )
              }
            >
              <X size={14} />
            </button>
            {editingId === item.id && (
              <form
                className="folder-edit"
                onSubmit={(event) => {
                  event.preventDefault();
                  saveFolder(item.id);
                }}
              >
                <input
                  className="library-search"
                  list="bookmark-folders"
                  autoFocus
                  maxLength={200}
                  placeholder="Ordner, z. B. Arbeit/Projekte (leer = ohne Ordner)"
                  value={folderDraft}
                  onChange={(event) => setFolderDraft(event.target.value)}
                  onKeyDown={(event) => event.key === "Escape" && setEditingId(null)}
                />
              </form>
            )}
          </li>
        ))}
      </ul>
      </div>
      ))}
      <datalist id="bookmark-folders">
        {folderNames.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
    </div>
  );
}

/** Downloads dieser Sitzung (nur im Speicher). Dateien liegen im Download-Ordner des Systems. */
export function DownloadsPanel({ state, send }: PanelProps) {
  const labels = {
    inProgress: "Läuft …",
    done: "Fertig",
    failed: "Fehlgeschlagen",
    cancelled: "Abgebrochen",
    blocked: "Blockiert (mehrere Downloads auf einmal)",
  } as const;
  const size = (bytes: number) =>
    bytes < 1024 * 1024
      ? `${Math.round(bytes / 1024)} KB`
      : `${(bytes / 1024 / 1024).toFixed(1).replace(".", ",")} MB`;
  const finished = state.downloads.some((item) => item.status !== "inProgress");

  return (
    <div className="panel">
      <div className="panel-heading">
        <Download size={16} />
        <strong>Downloads</strong>
        {finished && (
          <button className="panel-button" onClick={() => void send({ type: "clearDownloads" })}>
            <Trash2 size={13} /> Liste leeren
          </button>
        )}
      </div>
      {state.downloads.length === 0 && <small>Keine Downloads in dieser Sitzung.</small>}
      <ul className="library-list">
        {state.downloads.map((item) => (
          <li key={item.id}>
            <div className="library-link" title={item.url}>
              <span className="library-title">{item.fileName}</span>
              <span className="library-url">
                {labels[item.status]}
                {item.status === "inProgress" &&
                  item.receivedBytes > 0 &&
                  ` ${size(item.receivedBytes)}${item.totalBytes ? ` von ${size(item.totalBytes)}` : ""}`}
                {" · "}
                {item.url}
              </span>
              {item.status === "inProgress" && (
                <progress
                  className="download-progress"
                  aria-label={`Fortschritt ${item.fileName}`}
                  max={item.totalBytes ?? undefined}
                  value={item.totalBytes ? item.receivedBytes : undefined}
                />
              )}
              {item.dangerous && (
                <span className="download-warning">
                  <AlertTriangle size={12} /> Kann Code ausführen – nur öffnen, wenn du der Quelle vertraust.
                </span>
              )}
            </div>
            {item.status === "done" && (
              <button
                className="library-remove"
                aria-label="Im Ordner zeigen"
                title="Im Ordner zeigen"
                onClick={() => void send({ type: "revealDownload", payload: { id: item.id } })}
              >
                <FolderOpen size={14} />
              </button>
            )}
            <button
              className="library-remove"
              aria-label={item.status === "inProgress" ? "Abbrechen" : "Aus Liste entfernen"}
              title={item.status === "inProgress" ? "Abbrechen" : "Aus Liste entfernen"}
              onClick={() =>
                void send({
                  type: item.status === "inProgress" ? "cancelDownload" : "removeDownload",
                  payload: { id: item.id },
                })
              }
            >
              <X size={14} />
            </button>
          </li>
        ))}
      </ul>
      <small>Dateien werden nie automatisch geöffnet und nie überschrieben.</small>
    </div>
  );
}

/** Kleines Schild-Symbol für die Adressleiste, passend zur Shields-Stufe. */
export function ShieldIcon({ level, siteEnabled }: { level: ShieldsLevel; siteEnabled: boolean | null }) {
  if (level === "off" || siteEnabled === false) return <ShieldOff size={16} />;
  if (level === "strict") return <ShieldAlert size={16} />;
  return <ShieldCheck size={16} />;
}
