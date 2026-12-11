import { getState, useStore } from "./store";

/** Every interface text seen so far (Spanish key → English), for the text editor. */
export const texts = new Map<string, string>();

/**
 * Inline bilingual strings, as in Wallfy 1: t("Canciones", "Songs").
 * Texts edited in customize mode replace both languages.
 */
export function t(es: string, en: string) {
  if (!texts.has(es)) texts.set(es, en);
  const config = getState().config;
  const custom = (config?.design as { labels?: Record<string, string> } | undefined)?.labels?.[es];
  if (custom) return custom;
  return config?.language === "es" ? es : en;
}

/** Re-render the caller when the language or an edited text changes. */
export function useLanguage() {
  return useStore((s) => ({
    language: s.config?.language ?? "en",
    labels: (s.config?.design as { labels?: unknown } | undefined)?.labels,
  })).language;
}

export function formatTime(seconds: number) {
  if (!Number.isFinite(seconds) || seconds < 0) seconds = 0;
  const s = Math.floor(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rest = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${rest}` : `${m}:${rest}`;
}

export function formatTotal(seconds: number) {
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export function count(n: number, es: [string, string], en: [string, string]) {
  const [one, many] = getState().config?.language === "es" ? es : en;
  return `${n.toLocaleString()} ${n === 1 ? one : many}`;
}
