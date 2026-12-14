// Interface preferences (stored in the core config as `ui`), with defaults.
import { api } from "./api";
import { getState, notify, setState, useStore } from "./store";

export const DEFAULT_PREFS = {
  // Lyrics display (modeled on lyssna-lyrics' options).
  lyricSize: 36,
  lyricFont: "",
  lyricAlign: "left" as "left" | "center" | "right",
  lyricBlur: false,
  lyricGlow: true,
  lyricBackground: "cover" as "cover" | "animated" | "color" | "visualizer" | "none",
  lyricBackgroundBrightness: 100,
  lyricBackgroundBlur: 70,
  lyricOffsetMs: 0,
  /** Per-song offsets (track id → ms), added to the global one. */
  lyricSongOffsets: {} as Record<string, number>,
  lyricEarlyScrollMs: 200,
  lyricSmoothScroll: true,
  lyricFollowButton: true,
  lyricBackgroundVocals: true,
  lyricFlipDuet: false,
  lyricLineHover: true,
  lyricSimple: false,
  lyricHideHeader: false,
  lyricCountdown: true,
  /** Estimate word timing for line-synced lyrics, so the fill moves word by word. */
  lyricWordSync: true,
  romanize: false,
  romanizeBelow: true,
  romajiAsWritten: true,
  translate: false,
  translateTo: "",
  // Visualizer (concept of alonsocarballar/wave-visualizer, reimplemented on real audio).
  vizBars: 84,
  vizSensitivity: 1,
  vizFriction: 0.85,
  vizTension: 0.08,
  vizDelayMs: 0,
  vizNeon: true,
  vizMirror: false,
  vizManualColors: false,
  vizColorBottom: "#b8a3f6",
  vizColorTop: "#ffffff",
  vizOpacity: 100,
  // Animations that follow the beat.
  beatsPerLoop: 4,
  // Panels.
  nowPlayingPanel: true,
  /** User equalizer presets: name → dB per band. */
  eqPresets: {} as Record<string, number[]>,
};

export type Prefs = typeof DEFAULT_PREFS;

export function getPrefs(): Prefs {
  const saved = (getState().config?.ui ?? {}) as Partial<Prefs>;
  return { ...DEFAULT_PREFS, ...saved };
}

export function usePrefs(): Prefs {
  useStore((s) => s.config?.ui);
  return getPrefs();
}

let timer: ReturnType<typeof setTimeout> | undefined;

/** Update preferences immediately in the interface and save them shortly after. */
export function setPrefs(change: Partial<Prefs>) {
  setState((s) => (s.config ? { config: { ...s.config, ui: { ...(s.config.ui as object), ...change } } } : {}));
  clearTimeout(timer);
  timer = setTimeout(() => {
    api.setUi(getState().config?.ui ?? {}).catch((e) => notify(String(e), true));
  }, 400);
}

export function songOffset(id: string | null) {
  const prefs = getPrefs();
  return prefs.lyricOffsetMs + (id ? prefs.lyricSongOffsets[id] ?? 0 : 0);
}

/** Language for translations: the chosen one, or the interface language. */
export function translationTarget() {
  return getPrefs().translateTo || (getState().config?.language === "es" ? "es" : "en");
}
