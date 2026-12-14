import { useEffect, useRef, useState } from "preact/hooks";
import type { ComponentChildren } from "preact";
import type { Track } from "../api";
import { formatTime, t, useLanguage } from "../i18n";
import { albumArtist, albumLabel, artistLabel, artistsOf, openMenu, playFrom, toggleLike, trackCover, trackMenu, trackTitle } from "../library";
import { navigate, useStore } from "../store";
import { Cover } from "./Cover";
import { Icon } from "./Icon";

const ROW = 56;
const OVERSCAN = 8;

/**
 * Virtualized track table. `header` scrolls with the list (Spotify-style page header).
 * Double-click or Enter plays; the number column turns into a play button on hover.
 */
export function TrackList({ tracks, header, numbered = false, showAlbum = true, playlist, sort, onSort, empty }: {
  tracks: Track[];
  header?: ComponentChildren;
  numbered?: boolean;
  showAlbum?: boolean;
  playlist?: number;
  sort?: number;
  onSort?: (sort: number) => void;
  empty?: ComponentChildren;
}) {
  useLanguage();
  const scroller = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const head = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, height: 800, offset: 0, stuck: false });
  const [selected, setSelected] = useState<string | null>(null);
  const current = useStore((s) => s.player.current);
  const paused = useStore((s) => s.player.paused || !s.player.playing);
  const liked = useStore((s) => s.config?.liked);
  useStore((s) => s.config?.overrides);
  const likedSet = new Set(liked);

  useEffect(() => {
    const element = scroller.current!;
    const measure = () => {
      const offset = body.current ? body.current.offsetTop : 0;
      // The header is pinned once the rows' start reaches its sticky line. Themes may
      // change its size or offset, so read them instead of assuming.
      let stuck = false;
      if (head.current) {
        const style = getComputedStyle(head.current);
        const natural = offset - head.current.offsetHeight - (parseFloat(style.marginBottom) || 0);
        stuck = element.scrollTop + (parseFloat(style.top) || 0) >= natural - 0.5;
      }
      setView({ top: element.scrollTop, height: element.clientHeight, offset, stuck });
    };
    measure();
    element.addEventListener("scroll", measure, { passive: true });
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    if (body.current) observer.observe(body.current);
    return () => {
      element.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, [tracks.length > 0]);

  const relativeTop = view.top - view.offset;
  const first = Math.max(0, Math.floor(relativeTop / ROW) - OVERSCAN);
  const last = Math.min(tracks.length, Math.ceil((relativeTop + view.height) / ROW) + OVERSCAN);

  const sortHeader = (index: number, label: string, className: string) =>
    onSort
      ? <button class={`${className} wf-sort${sort === index ? " wf-active" : ""}`} onClick={() => onSort(index)}>{label}</button>
      : <span class={className}>{label}</span>;

  const keyboard = (event: KeyboardEvent) => {
    if (!selected) return;
    const index = tracks.findIndex((t) => t.id === selected);
    if (event.key === "Enter") playFrom(tracks, selected);
    else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = tracks[Math.max(0, Math.min(tracks.length - 1, index + (event.key === "ArrowDown" ? 1 : -1)))];
      if (next) {
        setSelected(next.id);
        const element = scroller.current!;
        const y = view.offset + tracks.indexOf(next) * ROW;
        if (y < element.scrollTop + ROW) element.scrollTop = y - ROW;
        else if (y > element.scrollTop + element.clientHeight - 2 * ROW) element.scrollTop = y - element.clientHeight + 2 * ROW;
      }
    }
  };

  return (
    <div class="wf-scroll main-view-container__scroll-node os-viewport contentSpacing" ref={scroller} tabIndex={-1} onKeyDown={keyboard}>
      {header}
      {tracks.length === 0 ? <div class="wf-empty">{empty}</div> : (
        <div class={`wf-tracklist main-trackList-trackList main-trackList-indexable${showAlbum ? "" : " wf-tracklist-no-album"}`} role="grid">
          <div ref={head} class={`wf-track-head main-trackList-trackListHeader main-trackList-trackListHeaderRow${view.stuck ? " wf-stuck" : ""}`} role="row">
            <span class="wf-col-index">#</span>
            {sortHeader(0, t("Título", "Title"), "wf-col-title")}
            {showAlbum && sortHeader(2, t("Álbum", "Album"), "wf-col-album")}
            <span class="wf-col-like" />
            {onSort
              ? <button class={`wf-col-time wf-sort${sort === 3 ? " wf-active" : ""}`} onClick={() => onSort(3)} title={t("Duración", "Duration")}><Icon name="clock" size={16} /></button>
              : <span class="wf-col-time"><Icon name="clock" size={16} /></span>}
          </div>
          <div ref={body} class="wf-track-body" style={{ height: `${tracks.length * ROW}px` }}>
            {tracks.slice(first, last).map((track, i) => {
              const index = first + i;
              const playing = track.id === current;
              const isLiked = likedSet.has(track.id);
              return (
                <div key={track.id} role="row"
                  class={`wf-track main-trackList-trackListRow${playing ? " wf-playing main-trackList-active" : ""}${selected === track.id ? " wf-selected main-trackList-selected" : ""}`}
                  style={{ transform: `translateY(${index * ROW}px)` }}
                  onClick={() => setSelected(track.id)}
                  onDblClick={() => playFrom(tracks, track.id)}
                  onContextMenu={(e) => { setSelected(track.id); openMenu(e, trackMenu(track, tracks, { playlist })); }}>
                  <span class="wf-col-index">
                    <span class="wf-index-number">
                      {playing && !paused ? <span class="wf-equalizer main-trackList-playingIcon"><i /><i /><i /></span> : numbered ? (track.number || index + 1) : index + 1}
                    </span>
                    <button class="wf-index-play" title={t("Reproducir", "Play")} onClick={(e) => { e.stopPropagation(); playFrom(tracks, track.id); }}>
                      <Icon name="play" size={16} />
                    </button>
                  </span>
                  <span class="wf-col-title">
                    {showAlbum && <Cover src={trackCover(track, 80)} seed={track.album} size={80} class="wf-track-cover" />}
                    <span class="wf-track-text">
                      <span class="wf-track-title main-trackList-rowTitle">{trackTitle(track)}</span>
                      <span class="wf-track-artists main-trackList-rowSubTitle">
                        {artistsOf(track).map((name, n) => (
                          <>
                            {n > 0 && ", "}
                            <a onClick={(e) => { e.stopPropagation(); navigate({ view: "artist", name }); }}>{artistLabel(name)}</a>
                          </>
                        ))}
                      </span>
                    </span>
                  </span>
                  {showAlbum && (
                    <span class="wf-col-album">
                      <a onClick={(e) => { e.stopPropagation(); navigate({ view: "album", album: track.album, artist: albumArtist(track) }); }}>
                        {albumLabel(track.album, albumArtist(track))}
                      </a>
                    </span>
                  )}
                  <span class="wf-col-like">
                    <button class={`wf-like${isLiked ? " wf-active" : ""}`}
                      title={isLiked ? t("Quitar de favoritos", "Remove from liked songs") : t("Añadir a favoritos", "Add to liked songs")}
                      onClick={(e) => { e.stopPropagation(); toggleLike(track.id); }}>
                      <Icon name={isLiked ? "heartFilled" : "heart"} size={17} />
                    </button>
                  </span>
                  <span class="wf-col-time">
                    {formatTime(track.duration)}
                    <button class="wf-row-more" title={t("Más opciones", "More options")}
                      onClick={(e) => openMenu(e, trackMenu(track, tracks, { playlist }))}>
                      <Icon name="more" size={18} />
                    </button>
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
