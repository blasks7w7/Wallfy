import { render } from "preact";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type ConfigView, type Snapshot, type Track } from "./api";
import { EditMode } from "./components/EditMode";
import { Icon } from "./components/Icon";
import { Overlays } from "./components/Overlays";
import { PlayerBar } from "./components/PlayerBar";
import { QueuePanel } from "./components/QueuePanel";
import { AudioPanel } from "./components/AudioPanel";
import { NowPlaying } from "./components/NowPlaying";
import { Decorations, needsTempo } from "./components/Decorations";
import { getPrefs } from "./prefs";
import { Sidebar } from "./components/Sidebar";
import { redo, renderStyles, setEditing, undo } from "./design";
import { t, useLanguage } from "./i18n";
import { back, getState, navigate, notify, setState, subscribe, useStore } from "./store";
import { applyScheme, applyTheme, DEFAULT_SCHEME, refreshThemes } from "./theme";
import { CurrentView, SearchBox } from "./views/Views";
import "./styles/base.css";
import "./styles/features.css";

const fail = (error: unknown) => notify(String(error), true);

function indexTracks(tracks: Track[]) {
  return { tracks, byId: new Map(tracks.map((track) => [track.id, track])) };
}

async function start() {
  applyScheme(DEFAULT_SCHEME);
  await listen<Snapshot>("player", ({ payload }) => setState({ player: payload, playerAt: performance.now() }));
  await listen<ConfigView>("config", ({ payload }) => setState({ config: payload }));
  await listen<[number, number]>("library-progress", ({ payload }) => setState({ scanning: payload }));
  await listen<number>("library", async ({ payload: skipped }) => {
    const tracks = await api.tracks();
    setState({ ...indexTracks(tracks), scanning: null });
    if (skipped > 0) notify(t(`${skipped} carpetas no se pudieron leer`, `${skipped} folders could not be read`), true);
  });
  await listen<string>("error", ({ payload }) => notify(payload, true));
  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (getState().editing) return;
    if (payload.type === "enter" || payload.type === "over") setState({ dropping: true });
    else if (payload.type === "leave") setState({ dropping: false });
    else if (payload.type === "drop") {
      setState({ dropping: false });
      api.openFiles(payload.paths).catch(fail);
    }
  });
  const init = await api.init();
  setState({ ...indexTracks(init.tracks), config: init.config, scanning: init.scanning, ready: true });
  if (!getPrefs().nowPlayingPanel) setState({ panel: null });
  renderStyles();
  await refreshThemes().catch(fail);
  applyTheme();
  if (init.error) notify(init.error, true);
}

// Theme changes (from settings or another window) apply as soon as the config changes.
let lastConfig: ConfigView | null = null;
let lastQueue = -1;
let tempoFor: string | null = null;
subscribe(() => {
  const s = getState();
  if (s.config !== lastConfig) {
    lastConfig = s.config;
    applyTheme();
  }
  // The queue is shown in two panels; load it once per change.
  if (s.player.queue_version !== lastQueue) {
    lastQueue = s.player.queue_version;
    api.queue().then((queue) => setState({ queue })).catch(() => {});
  }
  // Tempo is estimated only when something shows or uses it.
  const id = s.player.current;
  const wanted = id && (needsTempo() || s.panel === "now" || (s.route.view === "settings" && s.settingsTab === "animations"));
  if (wanted && tempoFor !== id) {
    tempoFor = id;
    api.tempo(id).then((info) => { if (getState().player.current === id) setState({ tempo: { id, ...info } }); })
      .catch(() => { if (getState().player.current === id) setState({ tempo: null }); });
  }
});

async function openFiles() {
  const files = await open({
    multiple: true,
    title: t("Abrir canciones", "Open songs"),
    filters: [{ name: "Audio", extensions: ["flac", "mp3", "m4a", "opus", "ogg", "wav", "aac"] }],
  });
  if (files?.length) api.openFiles(files).catch(fail);
}

addEventListener("keydown", (event) => {
  const target = (event.target instanceof Element ? event.target : document.body) as HTMLElement;
  const typing = target.matches("input, textarea, select, [contenteditable]");
  const s = getState();
  const key = event.key.toLowerCase();
  if (event.key === "F2") {
    event.preventDefault();
    setEditing(!s.editing);
  } else if (event.ctrlKey && key === "z" && !typing) {
    event.preventDefault();
    const done = event.shiftKey ? redo() : undo();
    if (!done) notify(event.shiftKey ? t("No hay nada que rehacer", "Nothing to redo") : t("No hay nada que deshacer", "Nothing to undo"));
  } else if (event.ctrlKey && key === "y" && !typing) {
    event.preventDefault();
    redo();
  } else if (event.ctrlKey && key === "f") {
    event.preventDefault();
    document.getElementById("wf-search")?.focus();
  } else if (event.ctrlKey && key === "o") {
    event.preventDefault();
    openFiles().catch(fail);
  } else if (event.ctrlKey && key === "l") {
    event.preventDefault();
    if (s.route.view === "lyrics") back();
    else navigate({ view: "lyrics" });
  } else if (typing || s.prompt || s.details || s.editing) {
    if (event.key === "Escape" && typing) target.blur();
  } else if (event.key === " " && !target.matches("button")) {
    event.preventDefault();
    api.control("toggle").catch(fail);
  } else if (event.ctrlKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
    event.preventDefault();
    const volume = Math.min(1, Math.max(0, s.player.volume + (event.key === "ArrowUp" ? 0.05 : -0.05)));
    api.control("volume", volume).catch(fail);
  } else if (event.ctrlKey && event.key === "ArrowRight") {
    api.control("next").catch(fail);
  } else if (event.ctrlKey && event.key === "ArrowLeft") {
    api.control("previous").catch(fail);
  } else if (event.shiftKey && (event.key === "ArrowRight" || event.key === "ArrowLeft")) {
    api.control("seek-by", event.key === "ArrowRight" ? 5 : -5).catch(fail);
  } else if (event.altKey && event.key === "ArrowLeft") {
    back();
  }
});

// The context menu belongs to the app, except inside text fields.
addEventListener("contextmenu", (event) => {
  if (!(event.target instanceof Element && event.target.matches("input, textarea"))) event.preventDefault();
});

function App() {
  useLanguage();
  const panel = useStore((s) => s.panel);
  const editing = useStore((s) => s.editing);
  const canGoBack = useStore((s) => s.history.length > 0);
  return (
    <div class={`wf-app Root Root__top-container encore-dark-theme encore-base-set${panel ? " wf-with-panel Root__top-container--right-sidebar-visible" : ""}`}>
      <Decorations behind />
      <Sidebar />
      <main class="wf-main Root__main-view main-view-container" data-wf-el="main">
        <div class="wf-topbar main-topBar-container Root__globalNav main-globalNav-searchSection" data-wf-el="topbar">
          <button class="wf-icon-button main-topBar-historyButtons main-globalNav-historyButtons main-topBar-back" data-wf-el="topbar.back" disabled={!canGoBack} title={t("Atrás · Alt+←", "Back · Alt+←")} onClick={back}>
            <Icon name="back" />
          </button>
          <SearchBox />
          <div class="wf-topbar-actions">
            <button class={`wf-icon-button${editing ? " wf-active" : ""}`} data-wf-el="topbar.customize"
              title={t("Personalizar · F2", "Customize · F2")} onClick={() => setEditing(!editing)}>
              <Icon name="edit" />
            </button>
            <button class="wf-icon-button" data-wf-el="topbar.open" title={t("Abrir archivos · Ctrl+O", "Open files · Ctrl+O")} onClick={() => openFiles().catch(fail)}>
              <Icon name="file" />
            </button>
          </div>
        </div>
        <div class="wf-view main-view-container__scroll-node-child">
          <CurrentView />
        </div>
      </main>
      {panel === "queue" && <QueuePanel />}
      {panel === "now" && <NowPlaying />}
      {panel === "audio" && <AudioPanel />}
      <PlayerBar />
      <Decorations behind={false} />
      <Overlays />
      <EditMode />
    </div>
  );
}

render(<App />, document.getElementById("app")!);
start().catch(fail);
