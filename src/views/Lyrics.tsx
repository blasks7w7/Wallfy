// Synced lyrics. Timing, motion and options follow lyssna-lyrics (AGPL-3.0): per-word
// fill, emphasis on long notes, distance blur, spring scroll, romanization, translation
// and timing offsets. The frame loop writes to the DOM directly (no re-render per frame).
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { api, type LyricLine, type Lyrics, type RomanizedLine } from "../api";
import { Cover } from "../components/Cover";
import { Icon } from "../components/Icon";
import { Visualizer } from "../components/Visualizer";
import { t, useLanguage } from "../i18n";
import { caption, trackCover, trackTitle } from "../library";
import { getPrefs, setPrefs, songOffset, translationTarget, usePrefs } from "../prefs";
import { getState, livePosition, navigate, notify, setState, useStore } from "../store";

const GAP_MS = 4500;
const LONG_WORD_MS = 900;

interface Word { start: number; end: number; text: string }
interface Shown {
  line: LyricLine;
  words: Word[];
  reading?: { text: string; words: Word[] };
  translation?: string;
}
interface Gap { start: number; end: number; before: number }

const needsReading = /(?![\p{Script=Latin}\p{Script=Common}])\p{L}/u;

/**
 * Word timing for line-synced lyrics: the line's sung time is shared among its words by
 * length, so the fill moves word by word. CJK text without spaces splits per character.
 */
function estimateWords(line: LyricLine): Word[] {
  const pieces = /\s/.test(line.text.trim())
    ? line.text.match(/\S+\s*/gu) ?? []
    : [...line.text].filter((c) => c.trim());
  if (pieces.length < 2) return [{ start: line.start, end: line.end, text: line.text }];
  const weights = pieces.map((p) => Math.max(1, p.replace(/[^\p{L}\p{N}]/gu, "").length));
  const total = weights.reduce((a, b) => a + b, 0);
  const span = Math.max(300, line.end - line.start);
  // Singing rarely fills the whole gap before the next line.
  const sung = Math.min(span * 0.92, total * 140 + 600);
  let at = line.start;
  return pieces.map((text, i) => {
    const length = (sung * weights[i]) / total;
    const word = { start: at, end: at + length, text };
    at += length;
    return word;
  });
}

function gapsOf(lines: Shown[]): Gap[] {
  const main = lines.map((s, i) => ({ s, i })).filter(({ s }) => !s.line.background);
  const gaps: Gap[] = [];
  if (main[0] && main[0].s.line.start > 2500) gaps.push({ start: 0, end: main[0].s.line.start, before: main[0].i });
  for (let k = 1; k < main.length; k++) {
    const previous = main[k - 1].s.line, next = main[k].s.line;
    if (next.start - previous.end > GAP_MS) gaps.push({ start: previous.end, end: next.start, before: main[k].i });
  }
  return gaps;
}

function seek(ms: number) {
  const seconds = Math.max(0, ms / 1000);
  api.control("seek", seconds).catch((e) => notify(String(e), true));
  setState((s) => ({ player: { ...s.player, position: seconds }, playerAt: performance.now() }));
}

function WordSpans({ words, whole, text }: { words: Word[]; whole: boolean; text: string }) {
  if (whole) return <span class="wf-word wf-whole" data-text={text}>{text}</span>;
  return <>{words.map((word, w) => <span key={w} class="wf-word" data-text={word.text}>{word.text}</span>)}</>;
}

function Synced({ lyrics, shown, trackId }: { lyrics: Lyrics; shown: Shown[]; trackId: string }) {
  const prefs = usePrefs();
  const scroller = useRef<HTMLDivElement>(null);
  const userScrolled = useRef(0);
  const [following, setFollowing] = useState(true);
  const timed = lyrics.timing !== "static";
  const gaps = timed && prefs.lyricCountdown ? gapsOf(shown) : [];

  useLayoutEffect(() => {
    const root = scroller.current;
    if (!root || !timed) return;
    const lineEls = [...root.querySelectorAll<HTMLElement>(".wf-lyric-line")];
    const wordEls = lineEls.map((el) => [...el.querySelectorAll<HTMLElement>(".wf-lyric-main .wf-word")]);
    const readingEls = lineEls.map((el) => [...el.querySelectorAll<HTMLElement>(".wf-lyric-reading .wf-word")]);
    const gapEls = [...root.querySelectorAll<HTMLElement>(".wf-lyric-gap")];
    const last = new Map<HTMLElement, number>();
    const lastState: string[] = [];
    let anchor = -1, scrollY = root.scrollTop, velocity = 0, previous = performance.now(), frame = 0;
    const paint = (els: HTMLElement[], words: Word[], time: number) => {
      for (let w = 0; w < els.length && w < words.length; w++) {
        const word = words[w];
        const span = Math.max(1, word.end - word.start);
        const p = time <= word.start ? 0 : time >= word.end ? 1 : (time - word.start) / span;
        const rounded = Math.round(p * 100) / 100;
        const el = els[w];
        if (last.get(el) === rounded) continue;
        last.set(el, rounded);
        el.style.setProperty("--p", String(rounded));
        const singing = p > 0 && p < 1;
        el.classList.toggle("wf-singing", singing);
        el.classList.toggle("wf-long", singing && span >= LONG_WORD_MS);
      }
    };
    const loop = (now: number) => {
      frame = requestAnimationFrame(loop);
      const dt = Math.min(0.05, (now - previous) / 1000);
      previous = now;
      const p = getPrefs();
      const time = livePosition() * 1000 + songOffset(trackId);
      const scrollTime = time + p.lyricEarlyScrollMs;
      let next = -1;
      shown.forEach((s, i) => { if (!s.line.background && s.line.start <= scrollTime) next = i; });
      if (next === -1) next = shown.findIndex((s) => !s.line.background);
      const anchorChanged = next !== anchor;
      anchor = next;
      shown.forEach((s, i) => {
        const line = s.line;
        const state = line.start <= time && time < line.end ? "active" : time >= line.end ? "past" : "future";
        const distance = Math.min(6, Math.abs(i - anchor));
        const key = `${state}${distance}`;
        if (key !== lastState[i]) {
          lastState[i] = key;
          lineEls[i].dataset.state = state;
          lineEls[i].style.setProperty("--wf-distance", String(distance));
        }
        // Only lines near the current one need per-word work.
        if (distance <= 2 || state === "active") {
          paint(wordEls[i], s.words, time);
          if (s.reading) paint(readingEls[i], s.reading.words, time);
        }
      });
      gaps.forEach((gap, g) => {
        const el = gapEls[g];
        const active = gap.start <= time && time < gap.end - 300;
        if (el.dataset.active !== String(active)) el.dataset.active = String(active);
        if (active) el.style.setProperty("--p", String((time - gap.start) / (gap.end - gap.start)));
      });
      const follow = performance.now() - userScrolled.current > 3000;
      if (follow !== following) setFollowing(follow);
      const target = lineEls[anchor];
      if (follow && target) {
        const goal = Math.max(0, target.offsetTop - root.clientHeight * 0.32 + target.offsetHeight / 2);
        if (!p.lyricSmoothScroll || (anchorChanged && Math.abs(goal - scrollY) > root.clientHeight * 2)) {
          scrollY = goal;
          velocity = 0;
        } else {
          const stiffness = 90, damping = 2 * Math.sqrt(stiffness);
          velocity += (stiffness * (goal - scrollY) - damping * velocity) * dt;
          scrollY += velocity * dt;
          if (Math.abs(goal - scrollY) < 0.5 && Math.abs(velocity) < 1) { scrollY = goal; velocity = 0; }
        }
        if (Math.abs(root.scrollTop - scrollY) >= 0.5) root.scrollTop = scrollY;
      } else {
        scrollY = root.scrollTop;
        velocity = 0;
      }
    };
    frame = requestAnimationFrame(loop);
    const manual = () => { userScrolled.current = performance.now(); };
    root.addEventListener("wheel", manual, { passive: true });
    root.addEventListener("touchmove", manual, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      root.removeEventListener("wheel", manual);
      root.removeEventListener("touchmove", manual);
    };
  }, [shown]);

  const below = prefs.romanizeBelow;
  return (
    <div class={`wf-lyrics-scroll${timed ? " wf-timed" : ""}${prefs.lyricBlur ? " wf-blur" : ""}${prefs.lyricGlow ? " wf-glow" : ""}${prefs.lyricSimple ? " wf-simple" : ""}${prefs.lyricLineHover ? " wf-hover" : ""}`}
      ref={scroller} tabIndex={-1}
      style={{ "--wf-lyric-size": `${prefs.lyricSize}px`, "--wf-lyric-font": prefs.lyricFont || "inherit", textAlign: prefs.lyricAlign }}>
      <div class="wf-lyrics-lines">
        {shown.map((s, i) => {
          const opposite = s.line.opposite !== prefs.lyricFlipDuet;
          if (s.line.background && !prefs.lyricBackgroundVocals) return null;
          const replaced = s.reading && !below;
          return (
            <>
              {gaps.filter((g) => g.before === i).map((g) => (
                <div key={`gap-${g.start}`} class="wf-lyric-gap" data-active="false"><i /><i /><i /></div>
              ))}
              <div key={i} class={`wf-lyric-line${s.line.background ? " wf-background" : ""}${opposite ? " wf-opposite" : ""}`}
                data-state="future" onClick={timed ? () => seek(s.line.start - songOffset(trackId)) : undefined}>
                <div class={replaced ? "wf-lyric-reading" : "wf-lyric-main"}>
                  {replaced
                    ? <WordSpans words={s.reading!.words} whole={!timed || !s.reading!.words.length} text={s.reading!.text} />
                    : <WordSpans words={s.words} whole={!timed} text={s.line.text} />}
                </div>
                {s.reading && below && (
                  <div class="wf-lyric-reading wf-lyric-sub">
                    <WordSpans words={s.reading.words} whole={!timed || !s.reading.words.length} text={s.reading.text} />
                  </div>
                )}
                {s.translation && <div class="wf-lyric-translation">{s.translation}</div>}
              </div>
            </>
          );
        })}
      </div>
      {timed && !following && prefs.lyricFollowButton && (
        <button class="wf-button wf-lyrics-return" onClick={() => { userScrolled.current = 0; }}>
          <Icon name="lyrics" size={18} /> {t("Volver a la línea actual", "Back to the current line")}
        </button>
      )}
    </div>
  );
}

function OffsetControl({ id }: { id: string }) {
  const prefs = usePrefs();
  const own = prefs.lyricSongOffsets[id] ?? 0;
  const set = (value: number) => {
    const offsets = { ...prefs.lyricSongOffsets };
    if (value) offsets[id] = value;
    else delete offsets[id];
    setPrefs({ lyricSongOffsets: offsets });
  };
  return (
    <div class="wf-offset" title={t("Desfase de esta canción: + muestra la letra antes", "Offset for this song: + shows lyrics earlier")}>
      <button class="wf-icon-button" onClick={() => set(own - 100)}>−</button>
      <button class="wf-offset-value" onClick={() => set(0)} title={t("Restablecer", "Reset")}>{own > 0 ? "+" : ""}{(own / 1000).toFixed(1)} s</button>
      <button class="wf-icon-button" onClick={() => set(own + 100)}>+</button>
    </div>
  );
}

function Backdrop({ src }: { src: string }) {
  const prefs = usePrefs();
  const style = { filter: `brightness(${prefs.lyricBackgroundBrightness / 100})` };
  switch (prefs.lyricBackground) {
    case "none": return null;
    case "color": return <div class="wf-lyrics-backdrop wf-backdrop-color" style={style} />;
    case "visualizer": return <div class="wf-lyrics-backdrop wf-backdrop-viz" style={style}><Visualizer /></div>;
    case "animated":
      return (
        <div class="wf-lyrics-backdrop wf-backdrop-animated" style={style}>
          {[0, 1, 2].map((i) => <div key={i} style={{ backgroundImage: `url("${src}")`, filter: `blur(${prefs.lyricBackgroundBlur}px) saturate(1.6)` }} />)}
        </div>
      );
    default:
      return <div class="wf-lyrics-backdrop" style={{ ...style, backgroundImage: `url("${src}")`, filter: `blur(${prefs.lyricBackgroundBlur}px) saturate(1.5) brightness(${prefs.lyricBackgroundBrightness / 100})` }} />;
  }
}

export function LyricsView() {
  useLanguage();
  const prefs = usePrefs();
  const current = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  const sources = useStore((s) => s.config?.lyric_sources.join(","));
  const [state, setLyrics] = useState<{ id: string; lyrics: Lyrics | null; loading: boolean; error?: string } | null>(null);
  const [extras, setExtras] = useState<{ key: string; readings?: (RomanizedLine | null)[]; translations?: string[] }>({ key: "" });
  const [fullscreen, setFullscreen] = useState(false);

  const load = (id: string, refresh = false) => {
    setLyrics({ id, lyrics: null, loading: true });
    api.lyrics(id, refresh)
      .then((lyrics) => setLyrics((s) => (s?.id === id ? { id, lyrics, loading: false } : s)))
      .catch((error) => setLyrics((s) => (s?.id === id ? { id, lyrics: null, loading: false, error: String(error) } : s)));
  };
  useEffect(() => {
    if (current) load(current.id);
    else setLyrics(null);
  }, [current?.id, sources]);

  const lyrics = state?.lyrics ?? null;
  const hasReading = !!lyrics && lyrics.lines.some((l) => needsReading.test(l.text));
  const extrasKey = `${state?.id}|${lyrics?.source}|${prefs.romanize && hasReading}|${prefs.romajiAsWritten}|${prefs.translate}|${translationTarget()}`;

  // Romanization and translation load after the lyrics.
  useEffect(() => {
    if (!lyrics?.lines.length) return;
    const key = extrasKey;
    setExtras({ key });
    if (prefs.romanize && hasReading) {
      api.romanize(lyrics.lines, prefs.romajiAsWritten)
        .then((readings) => setExtras((e) => (e.key === key ? { ...e, readings } : e)))
        .catch((e) => notify(String(e), true));
    }
    if (prefs.translate) {
      api.translate(lyrics.lines.map((l) => l.text), translationTarget())
        .then((translations) => setExtras((e) => (e.key === key ? { ...e, translations } : e)))
        .catch((e) => notify(String(e), true));
    }
  }, [extrasKey]);

  const shown = useMemo<Shown[]>(() => {
    if (!lyrics) return [];
    const readings = extras.key === extrasKey ? extras.readings : undefined;
    const translations = extras.key === extrasKey ? extras.translations : undefined;
    return lyrics.lines.map((line, i) => {
      const words = line.words.length ? line.words
        : lyrics.timing === "line" && prefs.lyricWordSync ? estimateWords(line)
        : [{ start: line.start, end: line.end, text: line.text }];
      const reading = readings?.[i];
      const translation = translations?.[i];
      return {
        line,
        words,
        reading: reading && reading.text.trim() && reading.text.trim() !== line.text.trim()
          ? { text: reading.text, words: reading.words.map((w) => ({ start: w.start_ms, end: w.end_ms, text: w.text })) }
          : undefined,
        translation: translation && translation.trim() ? translation : undefined,
      };
    });
  }, [lyrics, extras, extrasKey, prefs.lyricWordSync]);

  const toggleFullscreen = async () => {
    const next = !fullscreen;
    setFullscreen(next);
    document.body.classList.toggle("wf-lyrics-fullscreen", next);
    await getCurrentWindow().setFullscreen(next).catch(() => {});
  };
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "F11") { e.preventDefault(); toggleFullscreen(); }
      else if (e.key === "Escape" && fullscreen) toggleFullscreen();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  });
  useEffect(() => () => {
    document.body.classList.remove("wf-lyrics-fullscreen");
    getCurrentWindow().setFullscreen(false).catch(() => {});
  }, []);

  if (!current) {
    return <div class="wf-lyrics-view"><div class="wf-empty">{t("Reproduce una canción para ver su letra.", "Play a song to see its lyrics.")}</div></div>;
  }
  return (
    <div class="wf-lyrics-view" data-wf-el="lyrics">
      <Backdrop src={trackCover(current, 300)} />
      <header class={`wf-lyrics-head${prefs.lyricHideHeader ? " wf-compact" : ""}`} data-wf-el="lyrics.header">
        {!prefs.lyricHideHeader && <Cover src={trackCover(current, 120)} seed={current.album} size={120} />}
        <div>
          {!prefs.lyricHideHeader && <><strong>{trackTitle(current)}</strong><span>{caption(current)}</span></>}
        </div>
        <div class="wf-lyrics-tools" data-wf-el="lyrics.tools">
          {lyrics && <span class="wf-lyrics-source" title={t("Fuente de la letra", "Lyrics source")}>{lyrics.source}{lyrics.timing === "word" ? " · " + t("por palabra", "word sync") : lyrics.timing === "line" ? " · " + t("por línea", "line sync") : ""}</span>}
          {lyrics?.timing !== "static" && <OffsetControl id={current.id} />}
          <button class={`wf-chip wf-small-chip${prefs.romanize ? " wf-active" : ""}`} disabled={!hasReading}
            title={hasReading ? t("Lectura en alfabeto latino (rōmaji, pinyin…)", "Latin-script reading (rōmaji, pinyin…)") : t("La letra ya está en alfabeto latino", "Lyrics are already in Latin script")}
            onClick={() => setPrefs({ romanize: !prefs.romanize })}>Aa</button>
          <button class={`wf-chip wf-small-chip${prefs.translate ? " wf-active" : ""}`}
            title={t("Traducir la letra (envía el texto a Google Translate)", "Translate lyrics (sends the text to Google Translate)")}
            onClick={() => setPrefs({ translate: !prefs.translate })}>{t("Traducir", "Translate")}</button>
          <button class="wf-icon-button" title={t("Buscar de nuevo", "Search again")} disabled={state?.loading} onClick={() => load(current.id, true)}>
            <Icon name="refresh" size={18} />
          </button>
          <button class="wf-icon-button" title={t("Pantalla completa · F11", "Fullscreen · F11")} onClick={toggleFullscreen}>
            <Icon name="fullscreen" size={18} />
          </button>
          <button class="wf-icon-button" title={t("Opciones de letras", "Lyrics options")}
            onClick={() => { setState({ settingsTab: "lyrics" }); navigate({ view: "settings" }); }}>
            <Icon name="settings" size={18} />
          </button>
        </div>
      </header>
      {state?.loading ? (
        <div class="wf-empty"><span class="wf-spinner" /> {t("Buscando la letra…", "Looking for lyrics…")}</div>
      ) : lyrics?.instrumental ? (
        <div class="wf-empty wf-lyrics-message">♪ {t("Instrumental", "Instrumental")}</div>
      ) : lyrics && lyrics.lines.length ? (
        <Synced key={`${state!.id}${lyrics.source}`} lyrics={lyrics} shown={shown} trackId={current.id} />
      ) : (
        <div class="wf-empty wf-lyrics-message">
          <p>{state?.error ?? t("No se encontró la letra de esta canción.", "No lyrics found for this song.")}</p>
          <p class="wf-muted">{getState().config?.online_lyrics
            ? t("Puedes añadir un archivo .lrc o .ttml con el mismo nombre que la canción.", "You can add an .lrc or .ttml file with the same name as the song.")
            : t("La búsqueda en internet está desactivada en Ajustes.", "Online search is turned off in Settings.")}</p>
        </div>
      )}
    </div>
  );
}
