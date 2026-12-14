import { useEffect, useRef, useState } from "preact/hooks";
import { api } from "../api";
import { formatTime, t, useLanguage } from "../i18n";
import { albumArtist, artistLabel, artistsOf, editTrack, openMenu, toggleLike, trackCover, trackMenu, trackTitle } from "../library";
import { back, getState, livePosition, navigate, notify, setState, useStore } from "../store";
import { Cover } from "./Cover";
import { setPrefs } from "../prefs";
import { Icon } from "./Icon";

const fail = (error: unknown) => notify(String(error), true);

/** Re-render every animation frame while `active`. */
export function useFrame(active: boolean) {
  const [, setTick] = useState(0);
  useEffect(() => {
    if (!active) return;
    let frame = 0;
    const loop = () => {
      setTick((n) => (n + 1) % 1e6);
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, [active]);
}

/** A horizontal slider; `onLive` fires while dragging, `onCommit` on release. */
function Slider({ value, max, onCommit, onLive, label, tip, class: extra = "", el }: {
  value: number; max: number; onCommit: (v: number) => void; onLive?: (v: number) => void;
  label: string; tip?: (v: number) => string; class?: string; el?: string;
}) {
  const track = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<number | null>(null);
  const [hover, setHover] = useState(false);
  const ratio = max > 0 ? Math.min(1, Math.max(0, (drag ?? value) / max)) : 0;
  const at = (event: PointerEvent) => {
    const rect = track.current!.getBoundingClientRect();
    return Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width)) * max;
  };
  return (
    <div ref={track} class={`wf-slider ${extra}${drag !== null ? " wf-dragging" : ""}`} role="slider" data-wf-el={el}
      aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={drag ?? value} tabIndex={0}
      onPointerEnter={() => setHover(true)} onPointerLeave={() => setHover(false)}
      onPointerDown={(e) => {
        if (max <= 0 || getState().editing) return;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        const v = at(e);
        setDrag(v);
        onLive?.(v);
      }}
      onPointerMove={(e) => {
        if (drag === null) return;
        const v = at(e);
        setDrag(v);
        onLive?.(v);
      }}
      onPointerUp={(e) => {
        if (drag === null) return;
        onCommit(at(e));
        setDrag(null);
      }}
      onKeyDown={(e) => {
        const step = max / 20;
        if (e.key === "ArrowRight") onCommit(Math.min(max, value + step));
        if (e.key === "ArrowLeft") onCommit(Math.max(0, value - step));
      }}>
      <div class="wf-slider-rail progress-bar__bg x-progressBar-progressBarBg">
        <div class="wf-slider-fill x-progressBar-fillColor progress-bar__fg" style={{ width: `${ratio * 100}%` }} />
      </div>
      <div class="wf-slider-thumb progress-bar__slider" style={{ left: `${ratio * 100}%` }} />
      {tip && (drag !== null || hover) && max > 0 && (
        <div class="wf-slider-tip" style={{ left: `${ratio * 100}%` }}>{tip(drag ?? value)}</div>
      )}
    </div>
  );
}

/** Only the progress row updates every frame. */
function Progress({ duration, moving }: { duration: number; moving: boolean }) {
  useFrame(moving);
  const current = useStore((s) => s.player.current);
  const position = current ? livePosition() : 0;
  return (
    <div class="wf-progress-row playback-bar" data-wf-el="player.progress">
      <span class="wf-time playback-bar__progress-time-elapsed">{formatTime(position)}</span>
      <Slider class="wf-progress playback-progressbar progress-bar" label={t("Posición", "Position")} value={position} max={duration} tip={formatTime}
        onCommit={(v) => {
          api.control("seek", v).catch(fail);
          setState((s) => ({ player: { ...s.player, position: v }, playerAt: performance.now() }));
        }} />
      <span class="wf-time main-playbackBarRemainingTime-container">{formatTime(duration)}</span>
    </div>
  );
}

export function PlayerBar() {
  useLanguage();
  const player = useStore((s) => s.player);
  const track = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  const liked = useStore((s) => !!s.player.current && !!s.config?.liked.includes(s.player.current));
  const panel = useStore((s) => s.panel);
  const lyricsOpen = useStore((s) => s.route.view === "lyrics");
  const equalized = useStore((s) => !!s.config?.equalizer.enabled || (s.config?.mix.crossfade ?? 0) > 0);
  useStore((s) => s.config?.overrides);
  const moving = player.playing && !player.paused;
  const [volume, setVolume] = useState<number | null>(null);
  const lastVolume = useRef(0.8);
  const duration = player.duration || track?.duration || 0;
  const shownVolume = volume ?? player.volume;

  const setVol = (v: number) => {
    v = Math.min(1, Math.max(0, v));
    setVolume(v);
    api.control("volume", v).catch(fail);
  };
  useEffect(() => {
    if (volume !== null && Math.abs(volume - player.volume) < 0.001) setVolume(null);
  }, [player.volume]);

  return (
    <footer class="wf-player Root__now-playing-bar main-nowPlayingBar-container main-nowPlayingBar-nowPlayingBar" data-wf-el="player">
      <div class="wf-now main-nowPlayingBar-left main-nowPlayingWidget-nowPlaying" data-wf-el="player.now">
        {track ? (
          <>
            <button class="wf-now-cover main-coverSlotCollapsed-container cover-art" data-wf-el="player.cover" title={t("Ir al álbum", "Go to album")}
              onClick={() => navigate({ view: "album", album: track.album, artist: albumArtist(track) })}
              onContextMenu={(e) => openMenu(e, [
                { label: t("Cambiar portada y título…", "Change cover and title…"), action: () => editTrack(track) },
                { label: t("Ir al álbum", "Go to album"), action: () => navigate({ view: "album", album: track.album, artist: albumArtist(track) }) },
              ])}>
              <Cover src={trackCover(track, 160)} seed={track.album} size={160} />
            </button>
            <div class="wf-now-text main-trackInfo-container" data-wf-el="player.text" onContextMenu={(e) => openMenu(e, trackMenu(track, [track]))}>
              <span class="wf-now-title main-trackInfo-name" title={trackTitle(track)}>{trackTitle(track)}</span>
              <span class="wf-now-artists main-trackInfo-artists">
                {artistsOf(track).map((name, n) => (
                  <>{n > 0 && ", "}<a onClick={() => navigate({ view: "artist", name })}>{artistLabel(name)}</a></>
                ))}
              </span>
            </div>
            <button class={`wf-like${liked ? " wf-active" : ""}`} data-wf-el="player.like" onClick={() => toggleLike(track.id)}
              title={liked ? t("Quitar de favoritos", "Remove from liked songs") : t("Añadir a favoritos", "Add to liked songs")}>
              <Icon name={liked ? "heartFilled" : "heart"} size={18} />
            </button>
          </>
        ) : (
          <span class="wf-now-empty">{t("Elige una canción para empezar", "Pick a song to start")}</span>
        )}
      </div>

      <div class="wf-transport main-nowPlayingBar-center player-controls" data-wf-el="player.transport">
        <div class="wf-controls player-controls__buttons">
          <button class={`wf-icon-button main-shuffleButton-button${player.shuffle ? " wf-active main-shuffleButton-active" : ""}`} data-wf-el="player.shuffle" title={t("Aleatorio", "Shuffle")}
            onClick={() => api.shuffle([]).catch(fail)}>
            <Icon name="shuffle" size={18} />
          </button>
          <button class="wf-icon-button main-skipBackButton-button" data-wf-el="player.previous" title={t("Anterior · Ctrl+←", "Previous · Ctrl+←")} disabled={!player.current}
            onClick={() => api.control("previous").catch(fail)}>
            <Icon name="previous" size={20} />
          </button>
          <button class="wf-play main-playPauseButton-button" data-wf-el="player.play" title={t("Reproducir / pausar · Espacio", "Play / pause · Space")} disabled={!player.current}
            onClick={() => api.control("toggle").catch(fail)}>
            <Icon name={moving ? "pause" : "play"} size={20} />
          </button>
          <button class="wf-icon-button main-skipForwardButton-button" data-wf-el="player.next" title={t("Siguiente · Ctrl+→", "Next · Ctrl+→")} disabled={!player.can_next && !player.current}
            onClick={() => api.control("next").catch(fail)}>
            <Icon name="next" size={20} />
          </button>
          <button class={`wf-icon-button wf-repeat main-repeatButton-button${player.repeat !== "off" ? " wf-active" : ""}`} data-wf-el="player.repeat"
            title={player.repeat === "one" ? t("Repetir: una canción", "Repeat: one track")
              : player.repeat === "all" ? t("Repetir: todo", "Repeat: all") : t("Repetir: desactivado", "Repeat: off")}
            onClick={() => api.control("repeat").catch(fail)}>
            <Icon name="repeat" size={18} />
            {player.repeat === "one" && <span class="wf-repeat-one">1</span>}
          </button>
        </div>
        <Progress duration={duration} moving={moving} />
      </div>

      <div class="wf-extra main-nowPlayingBar-right main-nowPlayingBar-extraControls" data-wf-el="player.extra">
        <button class={`wf-icon-button${lyricsOpen ? " wf-active" : ""}`} data-wf-el="player.lyrics" title={t("Letra", "Lyrics")}
          onClick={() => (lyricsOpen ? back() : navigate({ view: "lyrics" }))}>
          <Icon name="lyrics" size={19} />
        </button>
        <button class={`wf-icon-button${panel === "now" ? " wf-active" : ""}`} data-wf-el="player.nowplaying" title={t("Panel de reproducción", "Now playing panel")}
          onClick={() => { const open = panel !== "now"; setState({ panel: open ? "now" : null }); setPrefs({ nowPlayingPanel: open }); }}>
          <Icon name="nowPlaying" size={19} />
        </button>
        <button class={`wf-icon-button${panel === "queue" ? " wf-active" : ""}`} data-wf-el="player.queue" title={t("Cola", "Queue")}
          onClick={() => setState((s) => ({ panel: s.panel === "queue" ? null : "queue" }))}>
          <Icon name="queue" size={19} />
        </button>
        <button class={`wf-icon-button${panel === "audio" ? " wf-active" : ""}${equalized ? " wf-eq-on" : ""}`} data-wf-el="player.audio"
          title={t("Ecualizador y mezcla", "Equalizer and mixing")}
          onClick={() => setState((s) => ({ panel: s.panel === "audio" ? null : "audio" }))}>
          <Icon name="equalizer" size={19} />
        </button>
        <div class="wf-volume-group volume-bar" data-wf-el="player.volume"
          onWheel={(e) => { e.preventDefault(); setVol(shownVolume + (e.deltaY < 0 ? 0.05 : -0.05)); }}>
          <button class="wf-icon-button" title={shownVolume > 0 ? t("Silenciar", "Mute") : t("Activar sonido", "Unmute")}
            onClick={() => {
              if (shownVolume > 0) {
                lastVolume.current = shownVolume;
                setVol(0);
              } else setVol(lastVolume.current || 0.8);
            }}>
            <Icon name={shownVolume === 0 ? "mute" : shownVolume < 0.5 ? "volumeLow" : "volume"} size={20} />
          </button>
          <Slider class="wf-volume progress-bar" label={t("Volumen", "Volume")} value={shownVolume} max={1}
            tip={(v) => `${Math.round(v * 100)}%`} onLive={setVol} onCommit={setVol} />
          <span class="wf-volume-value">{Math.round(shownVolume * 100)}</span>
        </div>
      </div>
    </footer>
  );
}
