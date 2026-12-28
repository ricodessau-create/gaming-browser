/** Farbthemen und Klick-Sounds der Oberfläche (nur Komfort, lokal gemerkt). */
export const THEMES = [
  { id: "andromeda", label: "Andromeda", hue: 0 },
  { id: "nebula", label: "Nebula", hue: 55 },
  { id: "supernova", label: "Supernova", hue: 130 },
  { id: "aurora", label: "Aurora", hue: -75 }
] as const;

export type ThemeId = (typeof THEMES)[number]["id"];

function read(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Ohne Speicher gilt die Wahl bis zum Neustart.
  }
}

let theme: ThemeId = THEMES.find((entry) => entry.id === read("andromeda.theme"))?.id ?? "andromeda";
let sounds = read("andromeda.sounds") === "on";
let audio: AudioContext | null = null;

export const currentTheme = () => theme;
export const soundsEnabled = () => sounds;

function applyTheme() {
  const hue = THEMES.find((entry) => entry.id === theme)?.hue ?? 0;
  document.documentElement.style.filter = hue === 0 ? "" : `hue-rotate(${hue}deg)`;
}

export function setTheme(next: ThemeId) {
  theme = next;
  write("andromeda.theme", next);
  applyTheme();
}

/** Kurzer, leiser Ton; wird erzeugt, es liegt keine Tondatei bei. */
function blip() {
  audio ??= new AudioContext();
  const start = audio.currentTime;
  const tone = audio.createOscillator();
  const gain = audio.createGain();
  tone.type = "triangle";
  tone.frequency.setValueAtTime(520, start);
  tone.frequency.exponentialRampToValueAtTime(880, start + 0.06);
  gain.gain.setValueAtTime(0.05, start);
  gain.gain.exponentialRampToValueAtTime(0.001, start + 0.09);
  tone.connect(gain).connect(audio.destination);
  tone.start(start);
  tone.stop(start + 0.1);
}

export function setSounds(enabled: boolean) {
  sounds = enabled;
  write("andromeda.sounds", enabled ? "on" : "off");
  if (enabled) blip();
}

export function initLook() {
  applyTheme();
  document.addEventListener("click", (event) => {
    if (sounds && event.target instanceof Element && event.target.closest("button")) blip();
  });
}
