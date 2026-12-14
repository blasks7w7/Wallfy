// Small global store: components subscribe to a selected slice and only re-render
// when that slice changes.
import { useEffect, useReducer, useRef } from "preact/hooks";
import type { ConfigView, Snapshot, ThemeInfo, Track } from "./api";

export type Route =
  | { view: "home" | "songs" | "albums" | "artists" | "playlists" | "liked" | "recent" | "settings" | "lyrics" | "visualizer" | "stats" }
  | { view: "album"; album: string; artist: string }
  | { view: "artist"; name: string }
  | { view: "playlist"; index: number };

export interface MenuItem {
  label: string;
  action?: () => void;
  items?: MenuItem[];
  danger?: boolean;
  separator?: boolean;
}

export interface Prompt {
  title: string;
  value?: string;
  confirm: string;
  /** Without `input`, the prompt is a confirmation. */
  input?: boolean;
  danger?: boolean;
  message?: string;
  submit: (value: string) => Promise<void> | void;
}

/** "Edit details" dialog for a track, album, artist or playlist. */
export interface Details {
  /** Override key: track:<id>, album:<album>\0<artist>, artist:<name>, playlist:<index>. */
  key: string;
  kind: string;
  title: string;
  original: string;
  cover: string | null;
  hasCustomCover: boolean;
  round?: boolean;
  /** Song details beyond the title (tracks only). */
  track?: { artists: string[]; album: string; album_artist: string; year: string; number: number; edited: boolean };
}

export interface State {
  ready: boolean;
  config: ConfigView | null;
  tracks: Track[];
  byId: Map<string, Track>;
  player: Snapshot;
  /** When `player` arrived, to interpolate the position between updates. */
  playerAt: number;
  scanning: [number, number] | null;
  route: Route;
  history: Route[];
  search: string;
  queue: string[];
  panel: "queue" | "now" | "audio" | null;
  toast: { text: string; error: boolean; id: number } | null;
  menu: { x: number; y: number; items: MenuItem[] } | null;
  prompt: Prompt | null;
  dropping: boolean;
  editing: boolean;
  selected: string | null;
  details: Details | null;
  settingsTab: "general" | "library" | "audio" | "lyrics" | "animations" | "themes" | "texts";
  themes: ThemeInfo[];
  /** Tempo of the current track, for animations that follow the beat. */
  tempo: { id: string; bpm: number; offset: number; source: string } | null;
}

let state: State = {
  ready: false,
  config: null,
  tracks: [],
  byId: new Map(),
  player: {
    current: null, playing: false, paused: false, position: 0, duration: 0, volume: 0.8,
    shuffle: false, repeat: "off", can_next: false, queue_version: 0,
  },
  playerAt: performance.now(),
  scanning: null,
  route: { view: "home" },
  history: [],
  search: "",
  queue: [],
  panel: "now",
  toast: null,
  menu: null,
  prompt: null,
  dropping: false,
  editing: false,
  selected: null,
  details: null,
  settingsTab: "general",
  themes: [],
  tempo: null,
};

const listeners = new Set<() => void>();

export const getState = () => state;

/** Call `listener` after every state change. Returns an unsubscribe function. */
export function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function setState(patch: Partial<State> | ((s: State) => Partial<State>)) {
  state = { ...state, ...(typeof patch === "function" ? patch(state) : patch) };
  for (const listener of listeners) listener();
}

function shallowEqual(a: unknown, b: unknown) {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object" || !a || !b || Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a), kb = Object.keys(b);
  return ka.length === kb.length && ka.every((k) => Object.is((a as never)[k], (b as never)[k]));
}

export function useStore<T>(select: (s: State) => T): T {
  const [, force] = useReducer((n: number) => n + 1, 0);
  const selected = useRef<T>(select(state));
  const selector = useRef(select);
  selector.current = select;
  selected.current = select(state);
  useEffect(() => {
    const listener = () => {
      const next = selector.current(state);
      if (!shallowEqual(next, selected.current)) force(0);
    };
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  return selected.current;
}

export function navigate(route: Route) {
  setState((s) => ({ route, history: [...s.history.slice(-49), s.route], search: "" }));
}

export function back() {
  setState((s) => s.history.length
    ? { route: s.history[s.history.length - 1], history: s.history.slice(0, -1), search: "" }
    : {});
}

let toastId = 0;
export function notify(text: string, error = false) {
  const id = ++toastId;
  setState({ toast: { text, error, id } });
  setTimeout(() => setState((s) => (s.toast?.id === id ? { toast: null } : {})), error ? 7000 : 3500);
}

/**
 * Smooth playback clock. Core updates arrive twice a second; in between the position
 * advances with the wall clock. Small corrections are blended in over time instead of
 * jumping, so the time never steps backwards (which made lyrics flicker). Seeks and
 * track changes (large differences) jump immediately.
 */
const clock = { shown: 0, at: 0, track: null as string | null };

let frameCache = { at: -1, value: 0, player: null as Snapshot | null };

export function livePosition(s: State = state) {
  const now = performance.now();
  // Every caller in the same frame sees the same time.
  if (now - frameCache.at < 4 && frameCache.player === s.player) return frameCache.value;
  const value = computePosition(s, now);
  frameCache = { at: now, value, player: s.player };
  return value;
}

function computePosition(s: State, now: number) {
  const p = s.player;
  const target = !p.playing || p.paused
    ? p.position
    : Math.min(p.position + (now - s.playerAt) / 1000, p.duration || Infinity);
  if (clock.track !== p.current || !p.playing || p.paused) {
    clock.track = p.current;
    clock.shown = target;
    clock.at = now;
    return target;
  }
  const dt = Math.min(0.25, Math.max(0, (now - clock.at) / 1000));
  clock.at = now;
  const predicted = clock.shown + dt;
  const error = target - predicted;
  if (Math.abs(error) > 0.35) {
    clock.shown = target; // A seek or a stall: follow the core immediately.
  } else {
    // Absorb the drift gradually; never step back.
    clock.shown = Math.max(clock.shown, predicted + error * Math.min(1, dt * 4));
  }
  return clock.shown;
}
