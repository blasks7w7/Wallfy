import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "preact/hooks";
import { api, themeUrl, type LyricProvider } from "../api";
import { TextEditor } from "../components/EditMode";
import { Icon } from "../components/Icon";
import { setEditing } from "../design";
import { count, t, texts, useLanguage } from "../i18n";
import { updateConfig } from "../library";
import { getState, notify, setState, useStore, type State } from "../store";
import { BUILT_IN, DEFAULT_SCHEME, reapplyTheme, refreshThemes, schemesOf, type Scheme } from "../theme";
import { Visualizer } from "../components/Visualizer";
import { chooseDecoration } from "../components/EditMode";
import { DEFAULT_PREFS, setPrefs, usePrefs, type Prefs } from "../prefs";
import { chooseFolder } from "./Views";
import { EqualizerControls, MixControls } from "../components/AudioPanel";

const fail = (error: unknown) => notify(String(error), true);

function Toggle({ checked, onChange, label, help }: { checked: boolean; onChange: (v: boolean) => void; label: string; help?: string }) {
  return (
    <label class="wf-toggle-row">
      <span>
        <span>{label}</span>
        {help && <small class="wf-muted">{help}</small>}
      </span>
      <input type="checkbox" class="wf-toggle" checked={checked} onChange={(e) => onChange((e.target as HTMLInputElement).checked)} />
    </label>
  );
}

function Range({ label, value, min, max, step = 1, unit = "", onChange }: {
  label: string; value: number; min: number; max: number; step?: number; unit?: string; onChange: (v: number) => void;
}) {
  return (
    <label class="wf-field wf-range">
      <span>{label} · {Number.isInteger(step) ? value : value.toFixed(2)}{unit}</span>
      <input type="range" min={min} max={max} step={step} value={value} onInput={(e) => onChange(Number((e.target as HTMLInputElement).value))} />
    </label>
  );
}

function Choice<T extends string>({ label, value, options, onChange }: {
  label: string; value: T; options: [T, string][]; onChange: (v: T) => void;
}) {
  return (
    <div class="wf-field">
      <span>{label}</span>
      <div class="wf-row">
        {options.map(([id, text]) => (
          <button key={id} class={`wf-chip${value === id ? " wf-active" : ""}`} onClick={() => onChange(id)}>{text}</button>
        ))}
      </div>
    </div>
  );
}

function Flag({ prefs, name, label, help }: { prefs: Prefs; name: keyof Prefs; label: string; help?: string }) {
  return <Toggle checked={!!prefs[name]} onChange={(v) => setPrefs({ [name]: v } as Partial<Prefs>)} label={label} help={help} />;
}

function LyricsDisplay() {
  const prefs = usePrefs();
  const languages: [string, string][] = [["", t("Idioma de la interfaz", "Interface language")], ["en", "English"], ["es", "Español"], ["pt", "Português"], ["fr", "Français"], ["de", "Deutsch"], ["it", "Italiano"], ["ja", "日本語"], ["ko", "한국어"], ["zh-CN", "中文"]];
  return (
    <>
      <section>
        <h2>{t("Lectura y traducción", "Reading and translation")}</h2>
        <Flag prefs={prefs} name="romanize" label={t("Mostrar lectura latina (rōmaji, pinyin, romanización coreana…)", "Show Latin reading (rōmaji, pinyin, Korean romanization…)")}
          help={t("Se calcula en tu equipo; no se envía nada.", "Computed on your computer; nothing is sent.")} />
        <Flag prefs={prefs} name="romanizeBelow" label={t("Lectura debajo del original (si no, lo reemplaza)", "Reading below the original (otherwise replaces it)")} />
        <Flag prefs={prefs} name="romajiAsWritten" label={t("Rōmaji como se escribe en las letras (kyou, wa)", "Rōmaji as lyrics usually spell it (kyou, wa)")} />
        <Flag prefs={prefs} name="translate" label={t("Traducir la letra", "Translate lyrics")}
          help={t("Envía el texto de la letra a Google Translate. Los resultados se guardan en tu equipo.", "Sends the lyric text to Google Translate. Results are kept on your computer.")} />
        <label class="wf-field">
          <span>{t("Traducir a", "Translate to")}</span>
          <select class="wf-input" value={prefs.translateTo} onChange={(e) => setPrefs({ translateTo: (e.target as HTMLSelectElement).value })}>
            {languages.map(([code, name]) => <option key={code} value={code}>{name}</option>)}
          </select>
        </label>
      </section>
      <section>
        <h2>{t("Sincronización", "Timing")}</h2>
        <Flag prefs={prefs} name="lyricWordSync" label={t("Animar palabra por palabra las letras sincronizadas por línea", "Animate line-synced lyrics word by word")}
          help={t("Estima el tiempo de cada palabra a partir de la línea.", "Estimates each word's timing from the line.")} />
        <Range label={t("Desfase global", "Global offset")} unit=" ms" value={prefs.lyricOffsetMs} min={-2000} max={2000} step={50} onChange={(v) => setPrefs({ lyricOffsetMs: v })} />
        <Range label={t("Adelantar el desplazamiento", "Scroll ahead by")} unit=" ms" value={prefs.lyricEarlyScrollMs} min={0} max={1000} step={50} onChange={(v) => setPrefs({ lyricEarlyScrollMs: v })} />
        <Flag prefs={prefs} name="lyricSmoothScroll" label={t("Desplazamiento suave", "Smooth scrolling")} />
        <Flag prefs={prefs} name="lyricFollowButton" label={t("Botón para volver a la línea actual", "Button to return to the current line")} />
        <Flag prefs={prefs} name="lyricCountdown" label={t("Puntos de espera en las pausas largas", "Waiting dots during long breaks")} />
      </section>
      <section>
        <h2>{t("Aspecto", "Appearance")}</h2>
        <Range label={t("Tamaño del texto", "Text size")} unit=" px" value={prefs.lyricSize} min={18} max={72} onChange={(v) => setPrefs({ lyricSize: v })} />
        <label class="wf-field">
          <span>{t("Fuente de las letras (nombre instalado)", "Lyrics font (installed name)")}</span>
          <input class="wf-input" placeholder="Inter, Noto Sans JP…" value={prefs.lyricFont} onChange={(e) => setPrefs({ lyricFont: (e.target as HTMLInputElement).value })} />
        </label>
        <Choice label={t("Alineación", "Alignment")} value={prefs.lyricAlign} onChange={(v) => setPrefs({ lyricAlign: v })}
          options={[["left", t("Izquierda", "Left")], ["center", t("Centro", "Center")], ["right", t("Derecha", "Right")]]} />
        <Flag prefs={prefs} name="lyricBlur" label={t("Desenfocar las líneas lejanas", "Blur distant lines")} />
        <Flag prefs={prefs} name="lyricGlow" label={t("Brillo en las notas largas", "Glow on long notes")} />
        <Flag prefs={prefs} name="lyricBackgroundVocals" label={t("Mostrar coros de fondo", "Show background vocals")} />
        <Flag prefs={prefs} name="lyricFlipDuet" label={t("Invertir lados en los duetos", "Flip duet sides")} />
        <Flag prefs={prefs} name="lyricLineHover" label={t("Resaltar la línea bajo el cursor", "Highlight the line under the cursor")} />
        <Flag prefs={prefs} name="lyricSimple" label={t("Modo simple (sin animaciones)", "Simple mode (no animations)")} />
        <Flag prefs={prefs} name="lyricHideHeader" label={t("Ocultar portada y título", "Hide artwork and title")} />
        <Choice label={t("Fondo", "Background")} value={prefs.lyricBackground} onChange={(v) => setPrefs({ lyricBackground: v })}
          options={[["cover", t("Portada", "Artwork")], ["animated", t("Animado", "Animated")], ["visualizer", t("Visualizador", "Visualizer")], ["color", t("Color", "Color")], ["none", t("Ninguno", "None")]]} />
        <Range label={t("Brillo del fondo", "Background brightness")} unit="%" value={prefs.lyricBackgroundBrightness} min={20} max={150} step={5} onChange={(v) => setPrefs({ lyricBackgroundBrightness: v })} />
        <Range label={t("Desenfoque del fondo", "Background blur")} unit=" px" value={prefs.lyricBackgroundBlur} min={0} max={120} step={5} onChange={(v) => setPrefs({ lyricBackgroundBlur: v })} />
        <button class="wf-button wf-small" onClick={() => setPrefs(Object.fromEntries(Object.entries(DEFAULT_PREFS).filter(([k]) => k.startsWith("lyric") || k.startsWith("roman") || k.startsWith("translat") || k === "romajiAsWritten")) as Partial<Prefs>)}>
          {t("Restablecer opciones de letras", "Reset lyrics options")}
        </button>
      </section>
    </>
  );
}

function Animations() {
  const prefs = usePrefs();
  const current = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  const tempo = useStore((s) => s.tempo);
  const manual = useStore((s) => (s.player.current ? s.config?.bpm_overrides[s.player.current] : undefined));
  const [taps, setTaps] = useState<number[]>([]);
  const known = tempo && current && tempo.id === current.id ? tempo : null;
  const setBpm = (bpm: number | null) => {
    if (!current) return;
    updateConfig(api.setBpm(current.id, bpm).then((config) => {
      api.tempo(current.id).then((info) => setState({ tempo: { id: current.id, ...info } })).catch(() => {});
      return config;
    }));
  };
  const tap = () => {
    const now = performance.now();
    const recent = [...taps.filter((t) => now - t < 3000), now].slice(-9);
    setTaps(recent);
    if (recent.length >= 4) {
      const intervals = recent.slice(1).map((t, i) => t - recent[i]).sort((a, b) => a - b);
      const bpm = 60_000 / intervals[Math.floor(intervals.length / 2)];
      if (bpm >= 20 && bpm <= 400) setBpm(Math.round(bpm * 10) / 10);
    }
  };
  return (
    <>
      <section>
        <h2>{t("Ritmo (BPM)", "Tempo (BPM)")}</h2>
        <p class="wf-muted">{t("Las imágenes y GIF animados pueden seguir el pulso de la canción: añádelos desde el modo personalización. El BPM sale de la etiqueta del archivo, de una estimación local o de tu ajuste.",
          "Animated images and GIFs can follow the song's beat: add them from customize mode. The BPM comes from the file's tag, a local estimate or your own setting.")}</p>
        {current ? (
          <>
            <p><strong>{known ? `${known.bpm.toFixed(1)} BPM` : t("Calculando…", "Estimating…")}</strong>
              {known && <span class="wf-muted"> · {known.source === "manual" ? t("ajuste manual", "manual") : known.source === "tag" ? t("etiqueta del archivo", "file tag") : t("estimado", "estimated")}</span>}</p>
            <div class="wf-row">
              <button class="wf-button" onClick={tap}>{t("Marcar pulso", "Tap tempo")}{taps.length ? ` (${taps.length})` : ""}</button>
              <button class="wf-button" disabled={!known} onClick={() => known && setBpm(Math.round(known.bpm * 5) / 10)}>½×</button>
              <button class="wf-button" disabled={!known} onClick={() => known && setBpm(Math.min(400, known.bpm * 2))}>2×</button>
              <input class="wf-input wf-bpm-input" type="number" min="20" max="400" step="0.5" placeholder="BPM" value={manual ?? ""}
                onChange={(e) => { const v = Number((e.target as HTMLInputElement).value); setBpm(v >= 20 ? v : null); }} />
              {manual !== undefined && <button class="wf-button" onClick={() => setBpm(null)}>{t("Usar detección", "Use detection")}</button>}
            </div>
          </>
        ) : <p class="wf-muted">{t("Reproduce una canción para ver su BPM.", "Play a song to see its BPM.")}</p>}
        <button class="wf-button" onClick={() => chooseDecoration().then(() => setEditing(true)).catch(fail)}>
          <Icon name="image" size={18} /> {t("Añadir imagen o GIF…", "Add image or GIF…")}
        </button>
      </section>
      <section>
        <h2>{t("Visualizador", "Visualizer")}</h2>
        <div class="wf-viz-preview"><Visualizer /></div>
        <Range label={t("Barras", "Bars")} value={prefs.vizBars} min={16} max={160} onChange={(v) => setPrefs({ vizBars: v })} />
        <Range label={t("Sensibilidad", "Sensitivity")} value={prefs.vizSensitivity} min={0.4} max={2.5} step={0.05} onChange={(v) => setPrefs({ vizSensitivity: v })} />
        <Range label={t("Tensión (rapidez)", "Tension (speed)")} value={prefs.vizTension} min={0.02} max={0.4} step={0.01} onChange={(v) => setPrefs({ vizTension: v })} />
        <Range label={t("Fricción (suavidad)", "Friction (smoothness)")} value={prefs.vizFriction} min={0.5} max={0.97} step={0.01} onChange={(v) => setPrefs({ vizFriction: v })} />
        <Range label={t("Retraso", "Delay")} unit=" ms" value={prefs.vizDelayMs} min={0} max={500} step={10} onChange={(v) => setPrefs({ vizDelayMs: v })} />
        <Range label={t("Opacidad", "Opacity")} unit="%" value={prefs.vizOpacity} min={10} max={100} step={5} onChange={(v) => setPrefs({ vizOpacity: v })} />
        <Flag prefs={prefs} name="vizNeon" label={t("Efecto neón", "Neon effect")} />
        <Flag prefs={prefs} name="vizMirror" label={t("Espejo (desde el centro)", "Mirrored (from the center)")} />
        <Flag prefs={prefs} name="vizManualColors" label={t("Colores propios (si no, los del tema)", "Custom colors (otherwise the theme's)")} />
        {prefs.vizManualColors && (
          <div class="wf-row">
            <label class="wf-field"><span>{t("Abajo", "Bottom")}</span><input type="color" value={prefs.vizColorBottom} onInput={(e) => setPrefs({ vizColorBottom: (e.target as HTMLInputElement).value })} /></label>
            <label class="wf-field"><span>{t("Arriba", "Top")}</span><input type="color" value={prefs.vizColorTop} onInput={(e) => setPrefs({ vizColorTop: (e.target as HTMLInputElement).value })} /></label>
          </div>
        )}
      </section>
    </>
  );
}

function General() {
  const config = useStore((s) => s.config)!;
  return (
    <>
      <section>
        <h2>{t("Idioma", "Language")}</h2>
        <div class="wf-row">
          {[["es", "Español"], ["en", "English"]].map(([code, label]) => (
            <button key={code} class={`wf-chip${config.language === code ? " wf-active" : ""}`}
              onClick={() => updateConfig(api.preference("language", code))}>{label}</button>
          ))}
        </div>
      </section>
      <section>
        <h2>{t("Personalizar la interfaz", "Customize the interface")}</h2>
        <p class="wf-muted">{t("Mueve cualquier botón o sección, cambia iconos y textos, o escóndelos. Ctrl+Z deshace cada cambio.",
          "Move any button or section, change icons and texts, or hide them. Ctrl+Z undoes each change.")}</p>
        <button class="wf-button wf-primary" onClick={() => setEditing(true)}><Icon name="edit" size={18} /> {t("Entrar en modo personalización · F2", "Enter customize mode · F2")}</button>
      </section>
      <section>
        <h2>{t("Portadas y retratos", "Covers and portraits")}</h2>
        <Toggle checked={config.online_art} onChange={(v) => updateConfig(api.preference("online_art", v))}
          label={t("Buscar retratos de artistas y portadas que falten", "Find artist portraits and missing covers")}
          help={t("Consulta Deezer e iTunes con el nombre del artista y del álbum. Las imágenes se guardan en tu equipo.",
            "Looks up Deezer and iTunes with the artist and album name. Images are stored on your computer.")} />
        <p class="wf-muted">{t("Para cambiar la portada o el título de cualquier canción, álbum, artista o playlist: clic derecho → Editar detalles.",
          "To change the cover or title of any song, album, artist or playlist: right-click → Edit details.")}</p>
      </section>
      <section>
        <h2>{t("Atajos de teclado", "Keyboard shortcuts")}</h2>
        <dl class="wf-shortcuts">
          <dt>{t("Espacio", "Space")}</dt><dd>{t("Reproducir / pausar", "Play / pause")}</dd>
          <dt>Ctrl + ← / →</dt><dd>{t("Anterior / siguiente", "Previous / next")}</dd>
          <dt>Shift + ← / →</dt><dd>{t("Retroceder / avanzar 5 s", "Back / forward 5 s")}</dd>
          <dt>Ctrl + ↑ / ↓</dt><dd>{t("Subir / bajar volumen", "Volume up / down")}</dd>
          <dt>Ctrl + F</dt><dd>{t("Buscar", "Search")}</dd>
          <dt>Ctrl + O</dt><dd>{t("Abrir archivos", "Open files")}</dd>
          <dt>Ctrl + L</dt><dd>{t("Letra", "Lyrics")}</dd>
          <dt>F2</dt><dd>{t("Modo personalización", "Customize mode")}</dd>
          <dt>Ctrl + Z / Ctrl + Shift + Z</dt><dd>{t("Deshacer / rehacer cambios de diseño", "Undo / redo design changes")}</dd>
          <dt>{t("Teclas multimedia", "Media keys")}</dt><dd>{t("Funcionan también con la ventana en segundo plano", "Also work with the window in the background")}</dd>
        </dl>
      </section>
    </>
  );
}

function Library() {
  const config = useStore((s) => s.config)!;
  const scanning = useStore((s) => s.scanning);
  const total = useStore((s) => s.tracks.length);
  return (
    <section>
      <h2>{t("Carpeta de música", "Music folder")}</h2>
      <p class="wf-path">{config.folder ?? t("Sin carpeta", "No folder")}</p>
      <div class="wf-row">
        <button class="wf-button" onClick={chooseFolder}><Icon name="folder" size={18} /> {t("Cambiar carpeta", "Change folder")}</button>
        <button class="wf-button" disabled={!config.folder || !!scanning} onClick={() => api.rescan().catch(fail)}>
          <Icon name="refresh" size={18} /> {scanning ? t("Leyendo…", "Reading…") : t("Actualizar biblioteca", "Refresh library")}
        </button>
      </div>
      <p class="wf-muted">{count(total, ["canción", "canciones"], ["song", "songs"])}</p>
    </section>
  );
}

function LyricsSettings() {
  const config = useStore((s) => s.config)!;
  const [providers, setProviders] = useState<LyricProvider[]>([]);
  useEffect(() => { api.lyricProviders().then(setProviders).catch(fail); }, []);
  const order = config.lyric_sources;
  const list = [...order.map((id) => providers.find((p) => p.id === id)), ...providers.filter((p) => !order.includes(p.id))]
    .filter((p): p is LyricProvider => !!p);
  const save = (next: string[]) => updateConfig(api.preference("lyric_sources", next));
  const move = (id: string, delta: number) => {
    const next = [...order];
    const i = next.indexOf(id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= next.length) return;
    [next[i], next[j]] = [next[j], next[i]];
    save(next);
  };
  const english = config.language !== "es";
  return (
    <>
      <section>
        <Toggle checked={config.online_lyrics} onChange={(v) => updateConfig(api.preference("online_lyrics", v))}
          label={t("Buscar letras en internet", "Find lyrics online")}
          help={t("Solo se envían datos de la canción (título, artista, álbum, duración o ISRC). Nunca el audio.",
            "Only song details are sent (title, artist, album, length or ISRC). Never the audio.")} />
      </section>
      <section>
        <h2>{t("Proveedores", "Providers")}</h2>
        <p class="wf-muted">{t("Se consultan en este orden. Las letras sincronizadas por palabra tienen prioridad; si ninguno las tiene, se usa la mejor sincronización por línea y, si no, el texto sin tiempos.",
          "They are tried in this order. Word-synced lyrics win; otherwise the best line-synced lyrics are used, then plain text.")}</p>
        <ol class="wf-provider-list">
          {list.map((provider) => {
            const enabled = order.includes(provider.id);
            const index = order.indexOf(provider.id);
            return (
              <li key={provider.id} class={enabled ? "" : "wf-disabled"}>
                <input type="checkbox" class="wf-toggle" checked={enabled} title={enabled ? t("Desactivar", "Disable") : t("Activar", "Enable")}
                  onChange={() => save(enabled ? order.filter((id) => id !== provider.id) : [...order, provider.id])} />
                <div>
                  <strong>{provider.name}</strong>
                  <small class="wf-muted">{english ? provider.en : provider.es}</small>
                </div>
                <div class="wf-row">
                  <button class="wf-icon-button" disabled={!enabled || index === 0} title={t("Subir", "Move up")} onClick={() => move(provider.id, -1)}>↑</button>
                  <button class="wf-icon-button" disabled={!enabled || index === order.length - 1} title={t("Bajar", "Move down")} onClick={() => move(provider.id, 1)}>↓</button>
                </div>
              </li>
            );
          })}
        </ol>
        <p class="wf-muted wf-small-text">{t("Lyssna, Apple Music y Musixmatch no están incluidos: sus servicios no permiten el acceso desde otras aplicaciones sin un acuerdo.",
          "Lyssna, Apple Music and Musixmatch are not included: their services do not allow access from other apps without an agreement.")}</p>
      </section>
    </>
  );
}

function Swatches({ scheme }: { scheme: Scheme }) {
  const full = { ...DEFAULT_SCHEME, ...scheme };
  return (
    <span class="wf-swatches">
      {(["main", "sidebar", "player", "text", "button"] as const).map((key) => <i key={key} style={{ background: `#${full[key]}` }} />)}
    </span>
  );
}

function Themes() {
  const config = useStore((s) => s.config)!;
  const themes = useStore((s) => s.themes);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => { refreshThemes().catch(fail); }, []);
  const choose = (name: string, scheme = "") =>
    updateConfig(api.preference("theme", name).then(() => api.preference("color_scheme", scheme)));
  const installed = async (names: string[]) => {
    await refreshThemes();
    reapplyTheme();
    notify(names.length === 1 ? t(`Tema instalado: ${names[0]}`, `Theme installed: ${names[0]}`)
      : t(`${names.length} temas instalados`, `${names.length} themes installed`));
  };
  const install = async (source: { folder?: string; url?: string }) => {
    setBusy(true);
    try {
      await installed(await api.installTheme(source));
      setUrl("");
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };
  const fromFolder = async () => {
    const folder = await open({ directory: true, title: t("Carpeta del tema", "Theme folder") });
    if (typeof folder === "string") install({ folder });
  };
  return (
    <>
      <section>
        <h2>{t("Instalar temas", "Install themes")}</h2>
        <p class="wf-muted">{t("Los temas usan el formato de Spicetify: color.ini (esquemas de color), user.css y, opcionalmente, theme.js. Un repositorio con varios temas los instala todos.",
          "Themes use Spicetify's format: color.ini (color schemes), user.css and optionally theme.js. A repository with several themes installs all of them.")}</p>
        <form class="wf-row wf-install" onSubmit={(e) => { e.preventDefault(); if (url.trim()) install({ url: url.trim() }); }}>
          <input class="wf-input" placeholder="https://github.com/usuario/tema" value={url} disabled={busy}
            onInput={(e) => setUrl((e.target as HTMLInputElement).value)} />
          <button class="wf-button wf-primary" disabled={busy || !url.trim()}>{busy ? t("Instalando…", "Installing…") : t("Instalar", "Install")}</button>
        </form>
        <button class="wf-button" disabled={busy} onClick={() => fromFolder().catch(fail)}><Icon name="folder" size={18} /> {t("Instalar desde una carpeta…", "Install from a folder…")}</button>
      </section>
      <section>
        <h2>{t("Temas", "Themes")}</h2>
        <div class="wf-theme-grid">
          <div class={`wf-theme-card${config.theme === BUILT_IN ? " wf-active" : ""}`}>
            <div class="wf-theme-preview"><Swatches scheme={DEFAULT_SCHEME} /></div>
            <strong>Wallfy</strong>
            <small class="wf-muted">{t("Tema incluido", "Built-in theme")}</small>
            <button class="wf-button wf-small" disabled={config.theme === BUILT_IN} onClick={() => choose(BUILT_IN)}>
              {config.theme === BUILT_IN ? t("En uso", "In use") : t("Usar", "Use")}
            </button>
          </div>
          {themes.map((theme) => {
            const schemes = schemesOf(theme);
            const names = Object.keys(schemes);
            const active = config.theme === theme.name;
            const scheme = active ? config.color_scheme || names[0] || "" : names[0] || "";
            return (
              <div key={theme.name} class={`wf-theme-card${active ? " wf-active" : ""}`}>
                <div class="wf-theme-preview">
                  {theme.preview && <img src={themeUrl(theme.name, theme.preview)} alt="" loading="lazy" />}
                  {names.length > 0 && <Swatches scheme={schemes[scheme] ?? {}} />}
                </div>
                <strong>{theme.name}</strong>
                <small class="wf-muted">
                  {[names.length && count(names.length, ["esquema", "esquemas"], ["scheme", "schemes"]), theme.has_css && "CSS", theme.has_js && "JS"].filter(Boolean).join(" · ")}
                </small>
                {theme.has_js && (
                  <small class="wf-warning">
                    {config.trusted_scripts[theme.name] === theme.js_hash ? t("Código permitido", "Code allowed") : t("Incluye código: se pedirá permiso", "Includes code: you will be asked")}
                  </small>
                )}
                {names.length > 1 && (
                  <select class="wf-input wf-small" value={scheme} onChange={(e) => choose(theme.name, (e.target as HTMLSelectElement).value)}>
                    {names.map((name) => <option key={name} value={name}>{name}</option>)}
                  </select>
                )}
                <div class="wf-row">
                  <button class="wf-button wf-small" disabled={active} onClick={() => choose(theme.name, scheme)}>
                    {active ? t("En uso", "In use") : t("Usar", "Use")}
                  </button>
                  <button class="wf-button wf-small wf-danger-text" onClick={() => setState({
                    prompt: {
                      title: t("Eliminar tema", "Remove theme"),
                      message: t(`Se borrará «${theme.name}» de Wallfy.`, `“${theme.name}” will be removed from Wallfy.`),
                      confirm: t("Eliminar", "Remove"),
                      danger: true,
                      submit: async () => {
                        await updateConfig(api.removeTheme(theme.name));
                        await refreshThemes();
                      },
                    },
                  })}>{t("Eliminar", "Remove")}</button>
                </div>
              </div>
            );
          })}
        </div>
        <p class="wf-muted wf-small-text">{t("El CSS de los temas de Spicetify está escrito para Spotify: sus colores funcionan en Wallfy, pero sus estilos de diseño solo se aplican si el tema está hecho para Wallfy (clases wf-).",
          "Spicetify themes' CSS targets Spotify: their colors work in Wallfy, but layout styles only apply to themes made for Wallfy (wf- classes).")}</p>
      </section>
    </>
  );
}

function Texts() {
  useLanguage();
  const [filter, setFilter] = useState("");
  const query = filter.toLowerCase();
  const labels = ((getState().config?.design as { labels?: Record<string, string> } | undefined)?.labels) ?? {};
  const entries = [...texts.entries()]
    .filter(([es, en]) => !query || [es, en, labels[es] ?? ""].some((v) => v.toLowerCase().includes(query)))
    .sort(([a], [b]) => a.localeCompare(b));
  return (
    <section>
      <p class="wf-muted">{t("Cambia cualquier texto de la interfaz. Deja un campo vacío para recuperar el original. Ctrl+Z deshace.",
        "Change any interface text. Leave a field empty to restore the original. Ctrl+Z undoes.")}</p>
      <input class="wf-input" placeholder={t("Filtrar textos…", "Filter texts…")} value={filter}
        onInput={(e) => setFilter((e.target as HTMLInputElement).value)} />
      <div class="wf-text-list">
        {entries.slice(0, 300).map(([es, en]) => (
          <label key={es} class="wf-field">
            <span>{getState().config?.language !== "es" ? en : es}</span>
            <TextEditor source={es} english={en} />
          </label>
        ))}
      </div>
      <p class="wf-muted wf-small-text">{t("La lista incluye los textos de las pantallas que ya abriste.", "The list includes texts from screens you have opened.")}</p>
    </section>
  );
}

const TABS: { id: State["settingsTab"]; es: string; en: string }[] = [
  { id: "general", es: "General", en: "General" },
  { id: "library", es: "Biblioteca", en: "Library" },
  { id: "audio", es: "Audio", en: "Audio" },
  { id: "lyrics", es: "Letras", en: "Lyrics" },
  { id: "animations", es: "Animaciones", en: "Animations" },
  { id: "themes", es: "Temas", en: "Themes" },
  { id: "texts", es: "Textos", en: "Texts" },
];

export function Settings() {
  useLanguage();
  const tab = useStore((s) => s.settingsTab);
  const config = useStore((s) => s.config);
  if (!config) return null;
  return (
    <div class="wf-scroll">
      <div class="wf-settings">
        <h1 class="wf-view-title" data-wf-el="settings.title">{t("Ajustes", "Settings")}</h1>
        <div class="wf-tabs" role="tablist" data-wf-el="settings.tabs">
          {TABS.map((item) => (
            <button key={item.id} role="tab" aria-selected={tab === item.id} class={`wf-chip${tab === item.id ? " wf-active" : ""}`}
              onClick={() => setState({ settingsTab: item.id })}>{t(item.es, item.en)}</button>
          ))}
        </div>
        {tab === "general" && <General />}
        {tab === "library" && <Library />}
        {tab === "audio" && (
          <>
            <section><h2>{t("Ecualizador", "Equalizer")}</h2><EqualizerControls /></section>
            <section><h2>{t("Mezcla de pistas", "Track mixing")}</h2><MixControls /></section>
          </>
        )}
        {tab === "lyrics" && <><LyricsSettings /><LyricsDisplay /></>}
        {tab === "animations" && <Animations />}
        {tab === "themes" && <Themes />}
        {tab === "texts" && <Texts />}
      </div>
    </div>
  );
}
