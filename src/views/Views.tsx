import { open } from "@tauri-apps/plugin-dialog";
import { api, type Track } from "../api";
import { CardGrid, type CardData } from "../components/CardGrid";
import { Icon } from "../components/Icon";
import { PageHeader } from "../components/PageHeader";
import { TrackList } from "../components/TrackList";
import { count, formatTotal, t, useLanguage } from "../i18n";
import {
  albumCover, albumLabel, albums, artistCover, artistLabel, artists, byDiscAndNumber, collectionMenu, deletePlaylist,
  editAlbum, editArtist, editPlaylist, matches, newPlaylist, normalize, openMenu, playFrom, playlistCover,
  renamePlaylist, searchTerms, sortTracks, tracksFor, updateConfig, type Album, type Artist,
} from "../library";
import { getState, navigate, setState, useStore } from "../store";
import { Home } from "./Home";
import { LyricsView } from "./Lyrics";
import { Settings } from "./Settings";
import { StatsView } from "./Stats";
import { Visualizer } from "../components/Visualizer";
import { Cover } from "../components/Cover";
import { caption, trackCover, trackTitle } from "../library";

const total = (tracks: Track[]) => tracks.reduce((sum, t) => sum + t.duration, 0);
export const summary = (tracks: Track[]) => `${count(tracks.length, ["canción", "canciones"], ["song", "songs"])} · ${formatTotal(total(tracks))}`;

export async function chooseFolder() {
  const folder = await open({ directory: true, title: t("Carpeta de música", "Music folder") });
  if (typeof folder === "string") updateConfig(api.setFolder(folder));
}

export function useLibrary() {
  useLanguage();
  useStore((s) => s.config?.overrides);
  return {
    tracks: useStore((s) => s.tracks),
    config: useStore((s) => s.config),
    terms: searchTerms(useStore((s) => s.search)),
  };
}

export function Welcome() {
  return (
    <div class="wf-welcome">
      <img src="/wallfy.svg" alt="" width="96" height="96" />
      <h1>{t("Tu música, a tu manera", "Your music, your way")}</h1>
      <p>{t("Elige la carpeta donde guardas tu música. Wallfy la leerá, incluidas sus subcarpetas.",
        "Choose the folder where you keep your music. Wallfy reads it, including subfolders.")}</p>
      <button class="wf-button wf-primary" onClick={chooseFolder}>
        <Icon name="folder" /> {t("Elegir carpeta de música", "Choose music folder")}
      </button>
      <p class="wf-muted">{t("También puedes arrastrar archivos de audio a la ventana.", "You can also drop audio files onto the window.")}</p>
    </div>
  );
}

function Songs() {
  const { tracks, config, terms } = useLibrary();
  const scanning = useStore((s) => s.scanning);
  if (!config?.folder && tracks.length === 0) return <Welcome />;
  const sort = config?.sort ?? 0;
  const list = sortTracks(tracks.filter((track) => matches(track, terms)), sort);
  return (
    <TrackList tracks={list} sort={sort}
      onSort={(value) => updateConfig(api.preference("sort", value))}
      header={<PageHeader kind={t("Biblioteca", "Library")} title={t("Canciones", "Songs")} icon="music" compact
        details={scanning ? t(`Leyendo ${scanning[0]}/${scanning[1]}…`, `Reading ${scanning[0]}/${scanning[1]}…`) : summary(list)}
        tracks={list} />}
      empty={scanning ? t("Leyendo tu biblioteca…", "Reading your library…") : t("No hay canciones que coincidan.", "No matching songs.")} />
  );
}

function Liked() {
  const { config, terms } = useLibrary();
  const list = tracksFor(config?.liked ?? []).reverse().filter((track) => matches(track, terms));
  return (
    <TrackList tracks={list}
      header={<PageHeader kind={t("Playlist", "Playlist")} title={t("Favoritos", "Liked songs")} icon="heartFilled" details={summary(list)} tracks={list} />}
      empty={t("Pulsa el corazón de una canción para guardarla aquí.", "Tap the heart on a song to save it here.")} />
  );
}

function Recent() {
  const { config, terms } = useLibrary();
  const list = tracksFor(config?.recent ?? []).filter((track) => matches(track, terms));
  return (
    <TrackList tracks={list}
      header={<PageHeader kind={t("Historial", "History")} title={t("Recientes", "Recently played")} icon="clock" details={summary(list)} tracks={list} />}
      empty={t("Aquí aparecerán las canciones que escuches.", "Songs you play will show up here.")} />
  );
}

export const albumCard = (album: Album): CardData => ({
  key: album.key,
  title: albumLabel(album.name, album.artist),
  subtitle: [album.year, artistLabel(album.artist)].filter(Boolean).join(" · "),
  cover: albumCover(album.name, album.artist),
  icon: "album",
  open: () => navigate({ view: "album", album: album.name, artist: album.artist }),
  play: () => playFrom(album.tracks, album.tracks[0].id),
  menu: (e: MouseEvent) => openMenu(e, collectionMenu(album.tracks, () => editAlbum(album.name, album.artist), [
    { label: `${t("Ir a", "Go to")} ${artistLabel(album.artist)}`, action: () => navigate({ view: "artist", name: album.artist }) },
  ])),
});

export const artistCard = (artist: Artist): CardData => ({
  key: artist.name,
  title: artistLabel(artist.name),
  subtitle: count(artist.tracks.length, ["canción", "canciones"], ["song", "songs"]),
  cover: artistCover(artist.name),
  round: true,
  icon: "artist",
  open: () => navigate({ view: "artist", name: artist.name }),
  play: () => playFrom(artist.tracks, artist.tracks[0].id),
  menu: (e: MouseEvent) => openMenu(e, collectionMenu(artist.tracks, () => editArtist(artist.name))),
});

export function playlistCard(index: number): CardData | null {
  const playlist = getState().config?.playlists[index];
  if (!playlist) return null;
  const tracks = tracksFor(playlist.tracks);
  return {
    key: `${index}`,
    title: playlist.name,
    subtitle: count(playlist.tracks.length, ["canción", "canciones"], ["song", "songs"]),
    cover: playlistCover(index),
    icon: "playlist",
    open: () => navigate({ view: "playlist", index }),
    play: tracks.length ? () => playFrom(tracks, tracks[0].id) : undefined,
    menu: (e: MouseEvent) => openMenu(e, collectionMenu(tracks, () => editPlaylist(index), [
      { label: t("Renombrar", "Rename"), action: () => renamePlaylist(index) },
      { label: t("Eliminar", "Delete"), danger: true, action: () => deletePlaylist(index) },
    ])),
  };
}

function Albums() {
  const { terms } = useLibrary();
  const list = albums().filter((a) => terms.every((term) => normalize(`${albumLabel(a.name, a.artist)} ${artistLabel(a.artist)}`).includes(term)));
  return <CardGrid cards={list.map(albumCard)}
    header={<h1 class="wf-view-title" data-wf-el="albums.title">{t("Álbumes", "Albums")}</h1>}
    empty={t("No hay álbumes.", "No albums.")} />;
}

function Artists() {
  const { terms } = useLibrary();
  const list = artists().filter((a) => terms.every((term) => normalize(artistLabel(a.name)).includes(term)));
  return <CardGrid cards={list.map(artistCard)}
    header={<h1 class="wf-view-title" data-wf-el="artists.title">{t("Artistas", "Artists")}</h1>}
    empty={t("No hay artistas.", "No artists.")} />;
}

function Playlists() {
  const { config, terms } = useLibrary();
  const cards = (config?.playlists ?? [])
    .map((playlist, index) => ({ playlist, index }))
    .filter(({ playlist }) => terms.every((term) => normalize(playlist.name).includes(term)))
    .map(({ index }) => playlistCard(index))
    .filter((card): card is CardData => !!card);
  return <CardGrid cards={cards}
    header={
      <div class="wf-view-head">
        <h1 class="wf-view-title" data-wf-el="playlists.title">{t("Playlists", "Playlists")}</h1>
        <button class="wf-button" data-wf-el="playlists.create" onClick={() => newPlaylist()}><Icon name="plus" size={18} /> {t("Crear playlist", "Create playlist")}</button>
      </div>
    }
    empty={t("Crea una playlist con el botón + y añade canciones desde su menú (clic derecho).",
      "Create a playlist with + and add songs from their menu (right-click).")} />;
}

function AlbumPage({ album, artist }: { album: string; artist: string }) {
  useLibrary();
  const found = albums().find((a) => a.name === album && a.artist === artist);
  const list = found ? [...found.tracks].sort(byDiscAndNumber) : [];
  return (
    <TrackList tracks={list} numbered showAlbum={false}
      header={<PageHeader kind={t("Álbum", "Album")} title={albumLabel(album, artist)} cover={albumCover(album, artist, 480)} icon="album" tracks={list}
        onEdit={() => editAlbum(album, artist)}
        details={<><a onClick={() => navigate({ view: "artist", name: artist })}>{artistLabel(artist)}</a>
          {found?.year && ` · ${found.year}`} · {summary(list)}</>} />}
      empty={t("Este álbum ya no está en tu biblioteca.", "This album is no longer in your library.")} />
  );
}

function ArtistPage({ name }: { name: string }) {
  const { terms } = useLibrary();
  const artist = artists().find((a) => a.name === name);
  const songs = sortTracks((artist?.tracks ?? []).filter((track) => matches(track, terms)), 0);
  const own = albums().filter((album) => album.artist === name || album.tracks.some((t) => artist?.tracks.includes(t)));
  return (
    <TrackList tracks={songs}
      header={<>
        <PageHeader kind={t("Artista", "Artist")} title={artistLabel(name)} cover={artistCover(name, 480)} round icon="artist"
          onEdit={() => editArtist(name)} details={summary(artist?.tracks ?? [])} tracks={songs} />
        {own.length > 0 && (
          <section class="wf-section" data-wf-el="artist.albums">
            <h2>{t("Álbumes", "Albums")}</h2>
            <CardGrid cards={own.map(albumCard)} embedded shelf />
          </section>
        )}
        <h2 class="wf-section-title" data-wf-el="artist.songs">{t("Canciones", "Songs")}</h2>
      </>}
      empty={t("Sin canciones.", "No songs.")} />
  );
}

function PlaylistPage({ index }: { index: number }) {
  const { config, terms } = useLibrary();
  const playlist = config?.playlists[index];
  if (!playlist) return <div class="wf-empty">{t("Esta playlist ya no existe.", "This playlist no longer exists.")}</div>;
  const list = tracksFor(playlist.tracks).filter((track) => matches(track, terms));
  return (
    <TrackList tracks={list} playlist={index}
      header={<PageHeader kind={t("Playlist", "Playlist")} title={playlist.name} icon="playlist"
        cover={playlistCover(index, 480)} details={summary(list)} tracks={list} onEdit={() => editPlaylist(index)}
        actions={<button class="wf-icon-button wf-large" data-wf-el="page.more" title={t("Más opciones", "More options")}
          onClick={(e) => openMenu(e, [
            { label: t("Editar detalles…", "Edit details…"), action: () => editPlaylist(index) },
            { label: t("Eliminar", "Delete"), danger: true, action: () => deletePlaylist(index) },
          ])}><Icon name="more" size={24} /></button>} />}
      empty={t("Añade canciones con clic derecho → Añadir a playlist.", "Add songs with right-click → Add to playlist.")} />
  );
}

export function CurrentView() {
  const route = useStore((s) => s.route);
  const ready = useStore((s) => s.ready);
  if (!ready) return <div class="wf-empty">{t("Cargando…", "Loading…")}</div>;
  switch (route.view) {
    case "home": return <Home />;
    case "songs": return <Songs />;
    case "liked": return <Liked />;
    case "recent": return <Recent />;
    case "albums": return <Albums />;
    case "artists": return <Artists />;
    case "playlists": return <Playlists />;
    case "album": return <AlbumPage key={`${route.album}\0${route.artist}`} album={route.album} artist={route.artist} />;
    case "artist": return <ArtistPage key={route.name} name={route.name} />;
    case "playlist": return <PlaylistPage key={route.index} index={route.index} />;
    case "settings": return <Settings />;
    case "lyrics": return <LyricsView />;
    case "visualizer": return <VisualizerView />;
    case "stats": return <StatsView />;
  }
}

function VisualizerView() {
  useLanguage();
  const track = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  return (
    <div class="wf-visualizer-view" data-wf-el="visualizer">
      <Visualizer />
      {track && (
        <div class="wf-visualizer-info" data-wf-el="visualizer.info">
          <Cover src={trackCover(track, 160)} seed={track.album} size={160} />
          <div><strong>{trackTitle(track)}</strong><span>{caption(track)}</span></div>
        </div>
      )}
      <button class="wf-button wf-small wf-visualizer-settings" onClick={() => { setState({ settingsTab: "animations" }); navigate({ view: "settings" }); }}>
        <Icon name="settings" size={16} /> {t("Ajustar visualizador", "Visualizer settings")}
      </button>
    </div>
  );
}

/** Search box; hidden where it has nothing to search. */
export function SearchBox() {
  useLanguage();
  const search = useStore((s) => s.search);
  const view = useStore((s) => s.route.view);
  if (view === "settings" || view === "lyrics" || view === "visualizer" || view === "stats") return null;
  return (
    <label class="wf-search main-topBar-searchBar x-searchInput-searchInput main-globalNav-searchContainer" data-wf-el="topbar.search">
      <Icon name="search" size={18} />
      <input id="wf-search" class="x-searchInput-searchInputInput" type="search" value={search} spellcheck={false}
        placeholder={t("Buscar canciones, artistas o álbumes", "Search songs, artists or albums")}
        onInput={(e) => {
          const value = (e.target as HTMLInputElement).value;
          // Searching from Home jumps to the song list.
          setState((s) => (s.route.view === "home" && value ? { search: value, route: { view: "songs" }, history: [...s.history, s.route] } : { search: value }));
        }} />
    </label>
  );
}
