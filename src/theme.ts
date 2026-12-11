import { api, themeUrl, type ThemeInfo } from "./api";
import { t } from "./i18n";
import { getState, notify, setState, subscribe } from "./store";

// Color schemes use Spicetify's `color.ini` keys, so community schemes can be imported.
// Each key becomes `--wf-<key>` (hex) and `--wf-rgb-<key>` ("r,g,b" for rgba()).
export const COLOR_KEYS = [
  "text", "subtext", "main", "main-elevated", "highlight", "highlight-elevated", "sidebar", "player",
  "card", "shadow", "selected-row", "button", "button-active", "button-disabled", "tab-active",
  "notification", "notification-error", "misc",
] as const;

export type Scheme = Partial<Record<(typeof COLOR_KEYS)[number], string>>;

/** Wallfy's built-in scheme (Wallfy 1's Obsidian palette). */
export const DEFAULT_SCHEME: Scheme = {
  text: "efecf5",
  subtext: "9b97a9",
  main: "0e0e12",
  "main-elevated": "18181f",
  highlight: "22222b",
  "highlight-elevated": "2b2b36",
  sidebar: "121217",
  player: "15151b",
  card: "1c1c24",
  shadow: "000000",
  "selected-row": "d8ccff",
  button: "b8a3f6",
  "button-active": "cbb9ff",
  "button-disabled": "3a3946",
  "tab-active": "2b2b36",
  notification: "6f5d99",
  "notification-error": "d9425a",
  misc: "8d899b",
};

/** Parse a Spicetify-style color.ini into named schemes. */
export function parseColorIni(source: string): Record<string, Scheme> {
  const schemes: Record<string, Scheme> = {};
  let current: Scheme | null = null;
  for (const raw of source.split(/\r?\n/)) {
    const line = raw.replace(/[;#].*$/, "").trim();
    if (!line) continue;
    const section = line.match(/^\[(.+)\]$/);
    if (section) {
      current = schemes[section[1].trim()] = {};
      continue;
    }
    const pair = line.match(/^([\w-]+)\s*=\s*([0-9a-fA-F]{6}|\$\{[^}]+\})$/);
    if (current && pair && (COLOR_KEYS as readonly string[]).includes(pair[1])) {
      current[pair[1] as keyof Scheme] = pair[2].toLowerCase();
    }
  }
  return schemes;
}

/** Spotify's "encore" tokens, which many Spicetify themes set or read. */
const ENCORE = `
  --background-base: var(--spice-main);
  --background-highlight: var(--spice-highlight);
  --background-press: var(--spice-highlight-elevated);
  --background-elevated-base: var(--spice-main-elevated);
  --background-elevated-highlight: var(--spice-highlight-elevated);
  --background-tinted-base: var(--spice-card);
  --background-tinted-highlight: var(--spice-highlight);
  --text-base: var(--spice-text);
  --text-subdued: var(--spice-subtext);
  --text-bright-accent: var(--spice-button);
  --essential-base: var(--spice-text);
  --essential-subdued: var(--spice-misc);
  --essential-bright-accent: var(--spice-button);
  --decorative-base: var(--spice-text);
  --decorative-subdued: var(--spice-card);`;

/** Wallfy's variables follow Spotify's, so a theme that changes those changes Wallfy. */
const WALLFY = `
  --wf-text: var(--text-base);
  --wf-subtext: var(--text-subdued);
  --wf-main: var(--background-base);
  --wf-main-elevated: var(--background-elevated-base);
  --wf-highlight: var(--background-highlight);
  --wf-highlight-elevated: var(--background-elevated-highlight);
  --wf-sidebar: var(--spice-sidebar);
  --wf-player: var(--spice-player);
  --wf-card: var(--spice-card);
  --wf-shadow: var(--spice-shadow);
  --wf-selected-row: var(--spice-selected-row);
  --wf-button: var(--essential-bright-accent);
  --wf-button-active: var(--spice-button-active);
  --wf-button-disabled: var(--spice-button-disabled);
  --wf-tab-active: var(--spice-tab-active);
  --wf-notification: var(--spice-notification);
  --wf-notification-error: var(--spice-notification-error);
  --wf-misc: var(--spice-misc);
${COLOR_KEYS.map((key) => `  --wf-rgb-${key}: var(--spice-rgb-${key});`).join("\n")}`;

export function applyScheme(scheme: Scheme) {
  const full = { ...DEFAULT_SCHEME, ...scheme };
  const values = COLOR_KEYS.map((key) => {
    const hex = /^[0-9a-f]{6}$/i.test(full[key] ?? "") ? full[key]! : DEFAULT_SCHEME[key]!;
    const rgb = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(",");
    return `  --spice-${key}: #${hex};\n  --spice-rgb-${key}: ${rgb};`;
  }).join("\n");
  let style = document.getElementById("wf-scheme") as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement("style");
    style.id = "wf-scheme";
    // Before the theme's user.css, so the theme can override any of these.
    const theme = document.getElementById("wf-theme-css") ?? document.getElementById("wf-design");
    document.head.insertBefore(style, theme);
  }
  style.textContent = `:root {\n${values}\n}\n:root, .encore-dark-theme {${ENCORE}\n}\n:root, .wf-app {${WALLFY}\n}`;
}

export const BUILT_IN = "Wallfy";

export async function refreshThemes() {
  const themes = await api.themes();
  setState({ themes });
  return themes;
}

export function schemesOf(theme: ThemeInfo | undefined) {
  return theme?.color_ini ? parseColorIni(theme.color_ini) : {};
}

let loadedScript: string | null = null;
let applied = "";

function setStylesheet(href: string | null) {
  let link = document.getElementById("wf-theme-css") as HTMLLinkElement | null;
  if (!href) return link?.remove();
  if (!link) {
    link = document.createElement("link");
    link.id = "wf-theme-css";
    link.rel = "stylesheet";
    // After base styles, before the customize-mode rules.
    document.head.insertBefore(link, document.getElementById("wf-design"));
  }
  if (link.getAttribute("href") !== href) link.href = href;
}

/**
 * A small stand-in for the Spicetify API that theme.js files expect, mapped onto
 * Wallfy's player. Scripts that rely on Spotify internals may still not work.
 */
function installSpicetifyShim() {
  const w = window as unknown as Record<string, unknown>;
  if (w.Spicetify) return;
  const listeners = new Map<string, Set<(event?: unknown) => void>>();
  const emit = (type: string) => listeners.get(type)?.forEach((fn) => { try { fn({ type, data: playerData() }); } catch { /* theme code */ } });
  const playerData = () => {
    const { player, byId } = getState();
    const track = player.current ? byId.get(player.current) : undefined;
    return {
      is_paused: player.paused || !player.playing,
      duration: Math.round(player.duration * 1000),
      item: track && {
        uri: `wallfy:track:${track.id}`,
        name: track.title,
        metadata: { title: track.title, artist_name: track.artists.join(", "), album_title: track.album, image_url: "", image_xlarge_url: "" },
      },
    };
  };
  let last = { current: null as string | null, paused: true };
  subscribe(() => {
    const { player } = getState();
    if (player.current !== last.current) emit("songchange");
    const paused = player.paused || !player.playing;
    if (paused !== last.paused) emit("onplaypause");
    last = { current: player.current, paused };
  });
  setInterval(() => emit("onprogress"), 1000);
  w.Spicetify = {
    Player: {
      get data() { return playerData(); },
      addEventListener: (type: string, fn: () => void) => { if (!listeners.has(type)) listeners.set(type, new Set()); listeners.get(type)!.add(fn); },
      removeEventListener: (type: string, fn: () => void) => listeners.get(type)?.delete(fn),
      isPlaying: () => { const p = getState().player; return p.playing && !p.paused; },
      getProgress: () => Math.round(getState().player.position * 1000),
      getDuration: () => Math.round(getState().player.duration * 1000),
      togglePlay: () => api.control("toggle"),
      next: () => api.control("next"),
      back: () => api.control("previous"),
    },
    Platform: { History: { listen: () => () => {}, location: { pathname: "/" }, push: () => {} } },
    Config: { current_theme: getState().config?.theme, color_scheme: getState().config?.color_scheme },
    showNotification: (text: string) => notify(String(text)),
    colorExtractor: async () => ({}),
    getAudioData: async () => ({ segments: [], beats: [] }),
    LocalStorage: { get: (k: string) => localStorage.getItem(k), set: (k: string, v: string) => localStorage.setItem(k, v) },
  };
}

function loadScript(theme: ThemeInfo) {
  if (loadedScript === theme.name) return;
  if (loadedScript) return location.reload(); // A running script cannot be unloaded.
  installSpicetifyShim();
  // If the script breaks (many expect Spotify internals), undo what it did to the page
  // and keep the theme's colors and CSS.
  const html = document.documentElement.className, body = document.body.className;
  const failed = (event: ErrorEvent | PromiseRejectionEvent) => {
    const source = "filename" in event ? event.filename : String((event as PromiseRejectionEvent).reason?.stack ?? "");
    if (!source.includes("theme.js")) return;
    removeEventListener("error", failed);
    removeEventListener("unhandledrejection", failed);
    document.documentElement.className = html;
    document.body.className = body;
    notify(t(`El código del tema «${theme.name}» no es compatible con Wallfy; se usan solo sus colores y estilos.`,
      `“${theme.name}”'s code is not compatible with Wallfy; only its colors and styles are used.`), true);
  };
  addEventListener("error", failed);
  addEventListener("unhandledrejection", failed);
  setTimeout(() => { removeEventListener("error", failed); removeEventListener("unhandledrejection", failed); }, 15_000);
  // Some scripts cover the page while they wait for Spotify, which never arrives here.
  setTimeout(() => {
    const before = new Set(`${html} ${body}`.split(/\s+/));
    let cleared = false;
    for (const element of [document.documentElement, document.body]) {
      for (const name of [...element.classList]) {
        if (!before.has(name) && /pending|loading|bootstrap|splash|booting/i.test(name)) {
          element.classList.remove(name);
          cleared = true;
        }
      }
    }
    if (cleared) notify(t(`Parte del código de «${theme.name}» espera a Spotify; Wallfy usa sus colores y estilos.`,
      `Part of “${theme.name}”'s code waits for Spotify; Wallfy uses its colors and styles.`));
  }, 8000);
  const script = document.createElement("script");
  script.id = "wf-theme-js";
  script.src = themeUrl(theme.name, "theme.js");
  script.onerror = () => notify(t(`No se pudo cargar theme.js de ${theme.name}`, `Could not load ${theme.name}'s theme.js`), true);
  document.body.append(script);
  loadedScript = theme.name;
}

/** Apply the configured theme: colors, user.css and, if trusted, theme.js. */
export function applyTheme() {
  const { config, themes } = getState();
  if (!config) return;
  const theme = themes.find((item) => item.name === config.theme);
  const key = JSON.stringify([config.theme, config.color_scheme, theme?.js_hash, config.trusted_scripts[config.theme], theme?.color_ini?.length]);
  if (key === applied) return;
  applied = key;
  if (!theme || config.theme === BUILT_IN) {
    applyScheme(DEFAULT_SCHEME);
    setStylesheet(null);
    if (loadedScript) location.reload();
    return;
  }
  const schemes = schemesOf(theme);
  const names = Object.keys(schemes);
  applyScheme(schemes[config.color_scheme] ?? schemes[names[0]] ?? {});
  setStylesheet(theme.has_css ? `${themeUrl(theme.name, "user.css")}?v=${theme.js_hash ?? ""}${Date.now() % 1e6}` : null);
  if (!theme.has_js) {
    if (loadedScript) location.reload();
    return;
  }
  if (theme.js_hash && config.trusted_scripts[theme.name] === theme.js_hash) {
    loadScript(theme);
    return;
  }
  setState({
    prompt: {
      title: t("Este tema incluye código", "This theme includes code"),
      message: t(
        `«${theme.name}» trae un archivo theme.js. Ese código se ejecutará dentro de Wallfy con acceso a tu biblioteca y reproducción. Actívalo solo si confías en quien publicó el tema. Sin él, se aplicarán igualmente los colores y el CSS.`,
        `“${theme.name}” ships a theme.js file. That code runs inside Wallfy with access to your library and playback. Only allow it if you trust the theme's author. Without it, the colors and CSS still apply.`),
      confirm: t("Permitir código", "Allow code"),
      danger: true,
      submit: async () => {
        const updated = await api.trustTheme(theme.name, theme.js_hash);
        setState({ config: updated });
        loadScript(theme);
      },
    },
  });
}

/** Re-apply even if nothing in the config changed (after installing or updating themes). */
export function reapplyTheme() {
  applied = "";
  applyTheme();
}
