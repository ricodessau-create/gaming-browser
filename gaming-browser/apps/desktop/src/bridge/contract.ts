// Spiegel von crates/ipc-contract/src/lib.rs – beide Dateien gemeinsam ändern.

export type ShieldsLevel = "off" | "standard" | "strict";
export type SearchEngine = "duckDuckGo" | "brave" | "google" | "bing";

export type PrivacySettings = {
  javascriptEnabled: boolean; cookiesEnabled: boolean; thirdPartyCookiesEnabled: boolean;
  imagesEnabled: boolean; popupsEnabled: boolean; autoplayEnabled: boolean; clipboardEnabled: boolean;
  webrtcEnabled: boolean; fingerprintingProtection: boolean; cameraEnabled: boolean;
  microphoneEnabled: boolean; locationEnabled: boolean; notificationsEnabled: boolean;
  automaticDownloadsEnabled: boolean; adBlockingEnabled: boolean; trackerBlockingEnabled: boolean;
  youtubeFilteringEnabled: boolean;
};
export type SitePrivacyOverrides = { [K in keyof PrivacySettings]?: boolean | null };
export type PrivacyPolicy = { global: PrivacySettings; sites: Record<string, SitePrivacyOverrides> };

export type Command =
  | { type: "getState" }
  | { type: "findInPage"; payload: { text: string; backwards: boolean } }
  | { type: "setSidePanel"; payload: { panel: SidePanel | null } }
  | { type: "setRamLimit"; payload: { mb: number | null } }
  | { type: "setCpuLimit"; payload: { percent: number | null } }
  | { type: "setNetworkLimit"; payload: { mbit: number | null } }
  | { type: "createTab"; payload: { url?: string | null } }
  | { type: "closeTab"; payload: { tabId: string } }
  | { type: "activateTab"; payload: { tabId: string } }
  | { type: "navigate"; payload: { tabId: string; input: string } }
  | { type: "goBack"; payload: { tabId: string } }
  | { type: "goForward"; payload: { tabId: string } }
  | {
      type: "finishLoading";
      payload: { tabId: string; title: string; success: boolean };
    }
  | { type: "setPinned"; payload: { tabId: string; pinned: boolean } }
  | { type: "setMuted"; payload: { tabId: string; muted: boolean } }
  | { type: "setGameMode"; payload: { enabled: boolean } }
  | { type: "setShieldsLevel"; payload: { level: ShieldsLevel } }
  | { type: "setSiteShields"; payload: { host: string; enabled: boolean } }
  | { type: "clearBrowsingData" }
  | { type: "revealDownload"; payload: { id: string } }
  | { type: "getPasswords" }
  | { type: "savePassword"; payload: { site: string; username: string; password: string } }
  | { type: "removePassword"; payload: { id: string } }
  | { type: "revealPassword"; payload: { id: string } }
  | { type: "generatePassword" }
  | { type: "fillPassword"; payload: { id: string } }
  | { type: "cancelDownload"; payload: { id: string } }
  | { type: "removeDownload"; payload: { id: string } }
  | { type: "clearDownloads" }
  | { type: "toggleBookmark"; payload: { tabId: string } }
  | { type: "setBookmarkFolder"; payload: { id: string; folder: string | null } }
  | { type: "exportBookmarks" }
  | { type: "exportSync"; payload: { passphrase: string } }
  | { type: "importSync"; payload: { data: string; passphrase: string } }
  | { type: "importBookmarks"; payload: { html: string } }
  | { type: "removeBookmark"; payload: { id: string } }
  | { type: "removeHistoryEntry"; payload: { id: string } }
  | { type: "clearHistory" }
  | { type: "pruneHistory"; payload: { days: number } }
  | { type: "clearCache" }
  | { type: "getLibrary" }
  | { type: "suggest"; payload: { query: string } }
  | { type: "reload"; payload: { tabId: string } }
  | { type: "setSearchEngine"; payload: { engine: SearchEngine } }
  | { type: "setPrivateMode"; payload: { enabled: boolean } }
  | { type: "getPrivacyPolicy" }
  | { type: "setGlobalPrivacySettings"; payload: { settings: PrivacySettings } }
  | { type: "setSitePrivacyOverrides"; payload: { url: string; overrides: SitePrivacyOverrides | null } }
  | {
      type: "evaluateRequest";
      payload: { url: string; sourceUrl: string; resource: string };
    };

export type TabDto = {
  id: string;
  title: string;
  url: string;
  isActive: boolean;
  isPinned: boolean;
  isMuted: boolean;
  isSleeping: boolean;
  heapMb: number | null;
  cpuPercent: number | null;
  canGoBack: boolean;
  canGoForward: boolean;
  isLoading: boolean;
};

export type SidePanel = "twitch" | "discord" | "whatsapp";

export type StateDto = {
  sidePanel: SidePanel | null;
  tabs: TabDto[];
  activeTabId: string | null;
  gameModeEnabled: boolean;
  gameRamLimitMb: number | null;
  gameCpuLimitPercent: number | null;
  shieldsLevel: ShieldsLevel;
  searchEngine: SearchEngine;
  blockedCount: number;
  /** Auf der aktiven Seite blockiert; null, wo nicht zählbar. */
  pageBlocked: number | null;
  blocklistEntries: number;
  privateMode: boolean;
  activeBookmarked: boolean;
  libraryRevision: number;
  downloads: DownloadItem[];
  activeHost: string | null;
  activeSiteShieldsEnabled: boolean | null;
  unavailablePrivacy: string[];
  ramLimitMb: number | null;
  memoryMb: number | null;
  cpuLimitPercent: number | null;
  networkLimitMbit: number | null;
  limitersAvailable: boolean;
};

export type DownloadItem = {
  id: string;
  fileName: string;
  url: string;
  status: "inProgress" | "done" | "failed" | "cancelled" | "blocked";
  dangerous: boolean;
  receivedBytes: number;
  totalBytes: number | null;
};
export type Suggestion = { title: string; url: string; bookmarked: boolean };
export type HistoryItem = { id: string; title: string; url: string; visitedAt: number };
export type BookmarkItem = { id: string; title: string; url: string; folder: string | null };

export type Response =
  | { type: "state"; payload: StateDto }
  | { type: "privacyPolicy"; payload: PrivacyPolicy }
  | { type: "suggestions"; payload: { items: Suggestion[] } }
  | { type: "library"; payload: { history: HistoryItem[]; bookmarks: BookmarkItem[] } }
  | { type: "verdict"; payload: { allowed: boolean; reason: string | null } }
  | { type: "passwords"; payload: { items: PasswordItem[]; available: boolean } }
  | { type: "password"; payload: { password: string } }
  | { type: "imported"; payload: { added: number; skipped: number } }
  | { type: "error"; payload: { message: string } };

export type PasswordItem = { id: string; origin: string; username: string; matches: boolean };

export const START_PAGE = "andromeda://start";
