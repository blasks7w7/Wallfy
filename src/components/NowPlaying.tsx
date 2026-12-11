import { api } from "../api";
import { t, useLanguage } from "../i18n";
import {
  albumArtist, albumLabel, artistLabel, artistsOf, caption, editTrack, newPlaylist, openMenu, toggleLike,
  trackCover, trackMenu, trackTitle, tracksFor, updateConfig,
} from "../library";
import { setPrefs } from "../prefs";
import { getState, navigate, notify, setState, useStore } from "../store";
import { Cover } from "./Cover";
import { Icon, type IconName } from "./Icon";
import { Visualizer } from "./Visualizer";

function Option({ icon, label, onClick, active, el }: { icon: IconName; label: string; onClick: (e: MouseEvent) => void; active?: boolean; el: string }) {
  return (
    <button class={`wf-np-option${active ? " wf-active" : ""}`} data-wf-el={el} onClick={onClick}>
      <Icon name={icon} size={18} />
      <span>{label}</span>
    </button>
  );
}

/** Right-hand "Now playing" panel: large artwork, details and quick options. */
export function NowPlaying() {
  useLanguage();
  const track = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  const liked = useStore((s) => !!s.player.current && !!s.config?.liked.includes(s.player.current));
  const route = useStore((s) => s.route.view);
  const queue = useStore((s) => s.queue);
  const tempo = useStore((s) => s.tempo);
  const playing = useStore((s) => s.player.playing && !s.player.paused);
  useStore((s) => s.config?.overrides);
  useStore((s) => s.player.queue_version);
  const upcoming = tracksFor(queue).slice(0, 4);
  const close = () => {
    setState({ panel: null });
    setPrefs({ nowPlayingPanel: false });
  };

  return (
    <aside class="wf-panel wf-now-playing Root__right-sidebar main-nowPlayingView-section" data-wf-el="nowplaying" aria-label={t("Reproduciendo", "Now playing")}>
      <div class="wf-panel-head">
        <h2>{t("Reproduciendo", "Now playing")}</h2>
        <button class="wf-icon-button" title={t("Cerrar", "Close")} onClick={close}><Icon name="close" size={18} /></button>
      </div>
      <div class="wf-panel-body">
        {!track ? (
          <p class="wf-muted">{t("Elige una canción para empezar.", "Pick a song to start.")}</p>
        ) : (
          <>
            <button class="wf-np-cover" data-wf-el="nowplaying.cover" title={t("Ir al álbum", "Go to album")}
              onClick={() => navigate({ view: "album", album: track.album, artist: albumArtist(track) })}
              onContextMenu={(e) => openMenu(e, [
                { label: t("Cambiar portada y detalles…", "Change cover and details…"), action: () => editTrack(track) },
                ...trackMenu(track, [track]),
              ])}>
              <Cover src={trackCover(track, 600)} seed={track.album} size={600} />
              {playing && <div class="wf-np-wave"><Visualizer /></div>}
            </button>
            <div class="wf-np-title-row" data-wf-el="nowplaying.title">
              <div class="wf-np-text">
                <strong title={trackTitle(track)}>{trackTitle(track)}</strong>
                <span>
                  {artistsOf(track).map((name, n) => (
                    <>{n > 0 && ", "}<a onClick={() => navigate({ view: "artist", name })}>{artistLabel(name)}</a></>
                  ))}
                </span>
                <a class="wf-np-album" onClick={() => navigate({ view: "album", album: track.album, artist: albumArtist(track) })}>
                  {albumLabel(track.album, albumArtist(track))}{track.year && ` · ${track.year}`}
                </a>
              </div>
              <button class={`wf-like${liked ? " wf-active" : ""}`} data-wf-el="nowplaying.like" onClick={() => toggleLike(track.id)}
                title={liked ? t("Quitar de favoritos", "Remove from liked songs") : t("Añadir a favoritos", "Add to liked songs")}>
                <Icon name={liked ? "heartFilled" : "heart"} size={22} />
              </button>
            </div>
            <div class="wf-np-options" data-wf-el="nowplaying.options">
              <Option el="nowplaying.lyrics" icon="lyrics" label={t("Letra", "Lyrics")} active={route === "lyrics"}
                onClick={() => navigate({ view: "lyrics" })} />
              <Option el="nowplaying.visualizer" icon="wave" label={t("Visualizador", "Visualizer")} active={route === "visualizer"}
                onClick={() => navigate({ view: "visualizer" })} />
              <Option el="nowplaying.queue" icon="queue" label={t("Cola", "Queue")} onClick={() => setState({ panel: "queue" })} />
              <Option el="nowplaying.edit" icon="edit" label={t("Editar detalles", "Edit details")} onClick={() => editTrack(track)} />
              <Option el="nowplaying.playlist" icon="playlist" label={t("Añadir a playlist", "Add to playlist")}
                onClick={(e) => openMenu(e, [
                  { label: t("Nueva playlist…", "New playlist…"), action: () => newPlaylist([track.id]) },
                  ...(getState().config?.playlists ?? []).map((p, index) => ({
                    label: p.name,
                    action: () => updateConfig(api.playlist("add", { index, ids: [track.id] }), t(`Añadida a ${p.name}`, `Added to ${p.name}`)),
                  })),
                ])} />
              <Option el="nowplaying.artist" icon="artist" label={t("Ir al artista", "Go to artist")}
                onClick={() => navigate({ view: "artist", name: artistsOf(track)[0] })} />
            </div>
            <dl class="wf-np-facts" data-wf-el="nowplaying.facts">
              {tempo?.id === track.id && <><dt>BPM</dt><dd>{Math.round(tempo.bpm)}{tempo.source === "manual" ? " ✎" : ""}</dd></>}
              {track.number > 0 && <><dt>{t("Pista", "Track")}</dt><dd>{track.number}</dd></>}
              <dt>{t("Archivo", "File")}</dt><dd title={track.file}>{track.file.split(".").pop()?.toUpperCase()}</dd>
            </dl>
            {upcoming.length > 0 && (
              <section class="wf-np-next" data-wf-el="nowplaying.next">
                <div class="wf-home-head">
                  <h3>{t("A continuación", "Up next")}</h3>
                  <button class="wf-link" onClick={() => setState({ panel: "queue" })}>{t("Ver cola", "Open queue")}</button>
                </div>
                {upcoming.map((item, index) => (
                  <div key={`${index}${item.id}`} class="wf-queue-row" onDblClick={() => api.control("queue-play", index).catch((e) => notify(String(e), true))}>
                    <Cover src={trackCover(item, 80)} seed={item.album} size={80} />
                    <div class="wf-queue-text"><span>{trackTitle(item)}</span><small>{caption(item)}</small></div>
                  </div>
                ))}
              </section>
            )}
          </>
        )}
      </div>
    </aside>
  );
}

