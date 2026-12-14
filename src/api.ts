// Typed bridge to the Rust core.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export interface Track {
  id: string;
  file: string;
  title: string;
  artist: string;
  artists: string[];
  album: string;
  album_artist: string;
  year: string;
  number: number;
  disc: number;
  duration: number;
  bpm: number | null;
  cover: boolean;
  isrc: string | null;
  /** Tag values before the user's edits, when the track was edited in Wallfy. */
  original?: { title: string; artists: string[]; album: string; album_artist: string; year: string; number: number };
}

export type Repeat = "off" | "all" | "one";

export interface Snapshot {
  current: string | null;
  playing: boolean;
  paused: boolean;
  position: number;
  duration: number;
  volume: number;
  shuffle: boolean;
  repeat: Repeat;
  can_next: boolean;
  queue_version: number;
}

export interface PlaylistView {
  name: string;
  tracks: string[];
  cover: string | null;
}

export interface OverrideView {
  title: string | null;
  cover: string | null;
}

export interface ConfigView {
  folder: string | null;
  volume: number;
  language: string;
  theme: string;
  color_scheme: string;
  sort: number;
  liked: string[];
  recent: string[];
  playlists: PlaylistView[];
  artist_names: Record<string, string>;
  artist_credits: Record<string, string[]>;
  online_lyrics: boolean;
  online_art: boolean;
  lyric_sources: string[];
  overrides: Record<string, OverrideView>;
  design: unknown;
  trusted_scripts: Record<string, string>;
  ui: unknown;
  bpm_overrides: Record<string, number>;
  equalizer: Equalizer;
  mix: Mix;
}

export interface Equalizer { enabled: boolean; preamp: number; bands: number[] }
export interface Mix { crossfade: number; on_skip: boolean; keep_albums: boolean; beat_sync: boolean }

export interface Init {
  config: ConfigView;
  tracks: Track[];
  scanning: [number, number] | null;
  error: string | null;
}

export interface LyricWord { start: number; end: number; text: string }
export interface LyricLine {
  start: number;
  end: number;
  text: string;
  words: LyricWord[];
  background: boolean;
  opposite: boolean;
}
export interface Lyrics {
  source: string;
  timing: "word" | "line" | "static";
  instrumental: boolean;
  lines: LyricLine[];
}
export interface LyricProvider { id: string; name: string; online: boolean; es: string; en: string }

export interface RomanizedLine {
  text: string;
  words: { text: string; start_ms: number; end_ms: number; from: number | null; estimated: boolean }[];
}
export interface TempoInfo { bpm: number; offset: number; source: "manual" | "tag" | "detected" }
export interface Sprite { sheet: string; frames: number; columns: number; width: number; height: number; duration: number }
export interface TrackDetails {
  reset?: boolean;
  artists?: string[];
  album?: string;
  album_artist?: string;
  year?: string;
  number?: number;
}

export interface ThemeInfo {
  name: string;
  color_ini: string | null;
  has_css: boolean;
  has_js: boolean;
  js_hash: string | null;
  preview: string | null;
}

export type Control = "toggle" | "play" | "pause" | "next" | "previous" | "seek" | "seek-by" | "volume" | "repeat" | "queue-remove" | "queue-play";

export const api = {
  init: () => invoke<Init>("init"),
  tracks: () => invoke<Track[]>("tracks"),
  setFolder: (path: string) => invoke<ConfigView>("set_folder", { path }),
  rescan: () => invoke<void>("rescan"),
  openFiles: (paths: string[]) => invoke<void>("open_files", { paths }),
  play: (id: string, pool: string[]) => invoke<void>("play", { id, pool }),
  control: (action: Control, value?: number) => invoke<void>("control", { action, value }),
  shuffle: (pool: string[]) => invoke<void>("shuffle", { pool }),
  enqueue: (ids: string[], next: boolean) => invoke<void>("enqueue", { ids, next }),
  queueMove: (from: number, to: number) => invoke<void>("queue_move", { from, to }),
  queue: () => invoke<string[]>("queue"),
  like: (id: string) => invoke<ConfigView>("like", { id }),
  playlist: (action: "create" | "rename" | "delete" | "add" | "remove", args: { index?: number; name?: string; ids?: string[] }) =>
    invoke<ConfigView>("playlist", { action, ...args }),
  preference: (name: string, value: unknown) => invoke<ConfigView>("preference", { name, value }),
  importImage: (path: string) => invoke<string>("import_image", { path }),
  /** `undefined` keeps a field, an empty string clears it. */
  setOverride: (key: string, title?: string, cover?: string, details?: TrackDetails) =>
    invoke<ConfigView>("set_override", { key, title, cover, details }),
  setUi: (ui: unknown) => invoke<ConfigView>("set_ui", { ui }),
  setAudio: (equalizer: Equalizer | null, mix: Mix | null) => invoke<ConfigView>("set_audio", { equalizer, mix }),
  romanize: (lines: LyricLine[], asWritten: boolean) => invoke<(RomanizedLine | null)[]>("romanize", { lines, asWritten }),
  translate: (lines: string[], target: string) => invoke<string[]>("translate", { lines, target }),
  spectrum: (bands: number) => invoke<number[]>("spectrum", { bands }),
  tempo: (id: string) => invoke<TempoInfo>("tempo", { id }),
  setBpm: (id: string, bpm: number | null) => invoke<ConfigView>("set_bpm", { id, bpm }),
  sprite: (path: string) => invoke<Sprite>("sprite", { path }),
  setDesign: (design: unknown) => invoke<ConfigView>("set_design", { design }),
  lyrics: (id: string, refresh = false) => invoke<Lyrics | null>("lyrics", { id, refresh }),
  lyricProviders: () => invoke<LyricProvider[]>("lyric_providers"),
  themes: () => invoke<ThemeInfo[]>("theme_list"),
  installTheme: (source: { folder?: string; url?: string }) => invoke<string[]>("theme_install", source),
  removeTheme: (name: string) => invoke<ConfigView>("theme_remove", { name }),
  trustTheme: (name: string, hash: string | null) => invoke<ConfigView>("theme_trust", { name, hash }),
};

const hex = (text: string) => Array.from(new TextEncoder().encode(text), (b) => b.toString(16).padStart(2, "0")).join("");
const art = (route: string, size: number, version?: string | null) =>
  `${convertFileSrc(route, "cover")}?s=${size}${version ? `&v=${version}` : ""}`;

/** Artwork routes served by the Rust core (`cover://`). */
export const covers = {
  track: (id: string, size = 300, version?: string | null) => art(`t/${id}`, size, version),
  album: (album: string, artist: string, size = 300, version?: string | null) => art(`al/${hex(`${album}\u0000${artist}`)}`, size, version),
  artist: (name: string, size = 300, version?: string | null) => art(`ar/${hex(name)}`, size, version),
  playlist: (index: number, size = 300, version?: string | null) => art(`pl/${index}`, size, version),
  file: (path: string) => art(`f/${hex(path)}`, 1200),
};

export const themeUrl = (name: string, file: string) => convertFileSrc(`${name}/${file}`, "theme");
