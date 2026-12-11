// Derived library data and shared actions.
import { api, covers, type ConfigView, type Track } from "./api";
import { t } from "./i18n";
import { getState, navigate, notify, setState, type Details, type MenuItem } from "./store";

export const UNKNOWN_ARTIST = "Artista desconocido";
export const UNKNOWN_ALBUM = "Sin álbum";

const custom = (key: string, config = getState().config) => config?.overrides[key];
export const albumKey = (album: string, artist: string) => `album:${album}\u0000${artist}`;

export function artistsOf(track: Track): string[] {
  // Credits and edits are applied by the core.
  return track.artists.length ? track.artists : [track.artist];
}

export function artistLabel(name: string, config = getState().config) {
  return config?.artist_names[name] ?? (name === UNKNOWN_ARTIST ? t(UNKNOWN_ARTIST, "Unknown artist") : name);
}

export function trackTitle(track: Track) {
  return track.title;
}

export function albumLabel(name: string, artist?: string) {
  const title = artist !== undefined ? custom(albumKey(name, artist))?.title : undefined;
  return title ?? (name === UNKNOWN_ALBUM ? t(UNKNOWN_ALBUM, "Unknown album") : name);
}

export function caption(track: Track) {
  return artistsOf(track).map((a) => artistLabel(a)).join(", ");
}

export function albumArtist(track: Track) {
  return track.album_artist || artistsOf(track)[0] || track.artist;
}

// ── Artwork URLs (the core falls back: custom → embedded → online) ──

export function trackCover(track: Track, size = 300) {
  const own = custom(`track:${track.id}`)?.cover;
  if (own || track.cover) return covers.track(track.id, size, own);
  return albumCover(track.album, albumArtist(track), size);
}

export function albumCover(album: string, artist: string, size = 300) {
  return covers.album(album, artist, size, `${custom(albumKey(album, artist))?.cover ?? ""}${getState().config?.online_art ? "o" : ""}`);
}

export function artistCover(name: string, size = 300) {
  return covers.artist(name, size, `${custom(`artist:${name}`)?.cover ?? ""}${getState().config?.online_art ? "o" : ""}`);
}

export function playlistCover(index: number, size = 300) {
  const playlist = getState().config?.playlists[index];
  return covers.playlist(index, size, `${playlist?.cover ?? ""}${playlist?.tracks[0] ?? ""}`);
}

// ── Search ──

/** Lowercase, without accents: "canción" matches "cancion". */
export function normalize(text: string) {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function matches(track: Track, terms: string[]) {
  if (!terms.length) return true;
  const haystack = normalize(`${track.title} ${track.original?.title ?? ""} ${caption(track)} ${track.album} ${track.file}`);
  return terms.every((term) => haystack.includes(term));
}

export function searchTerms(query: string) {
  return normalize(query).split(/\s+/).filter(Boolean);
}

// ── Albums and artists ──

export interface Album {
  key: string;
  name: string;
  artist: string;
  year: string;
  tracks: Track[];
}

export interface Artist {
  name: string;
  tracks: Track[];
}

// Memoized by the identity of `tracks` and `config`.
let memo: { tracks: Track[]; config: ConfigView | null; albums: Album[]; artists: Artist[] } | null = null;

function derive() {
  const { tracks, config } = getState();
  if (memo && memo.tracks === tracks && memo.config === config) return memo;
  const albums = new Map<string, Album>();
  const artists = new Map<string, Artist>();
  for (const track of tracks) {
    const artist = albumArtist(track);
    const key = `${track.album}\u0000${artist}`;
    let album = albums.get(key);
    if (!album) albums.set(key, (album = { key, name: track.album, artist, year: track.year, tracks: [] }));
    album.tracks.push(track);
    if (!album.year && track.year) album.year = track.year;
    for (const name of artistsOf(track)) {
      let entry = artists.get(name);
      if (!entry) artists.set(name, (entry = { name, tracks: [] }));
      entry.tracks.push(track);
    }
  }
  const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
  for (const album of albums.values()) album.tracks.sort(byDiscAndNumber);
  memo = {
    tracks,
    config,
    albums: [...albums.values()].sort((a, b) => collator.compare(albumLabel(a.name, a.artist), albumLabel(b.name, b.artist))),
    artists: [...artists.values()].sort((a, b) => collator.compare(artistLabel(a.name, config), artistLabel(b.name, config))),
  };
  return memo;
}

export const albums = () => derive().albums;
export const artists = () => derive().artists;

export function byDiscAndNumber(a: Track, b: Track) {
  return (a.disc || 1) - (b.disc || 1) || (a.number || 999) - (b.number || 999) || a.title.localeCompare(b.title);
}

export function sortTracks(tracks: Track[], sort: number) {
  const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
  const list = [...tracks];
  switch (sort) {
    case 1: return list.sort((a, b) => collator.compare(caption(a), caption(b)) || collator.compare(a.album, b.album) || byDiscAndNumber(a, b));
    case 2: return list.sort((a, b) => collator.compare(a.album, b.album) || byDiscAndNumber(a, b));
    case 3: return list.sort((a, b) => a.duration - b.duration);
    default: return list.sort((a, b) => collator.compare(trackTitle(a), trackTitle(b)));
  }
}

export function tracksFor(ids: string[]) {
  const byId = getState().byId;
  return ids.map((id) => byId.get(id)).filter((t): t is Track => !!t);
}

// ── Actions ──

function report(error: unknown) {
  notify(String(error), true);
}

/** Play `id` with `list` as the collection that follows it. */
export function playFrom(list: Track[], id: string) {
  api.play(id, list.map((t) => t.id)).catch(report);
}

export function shuffleList(list: Track[]) {
  if (!list.length) return;
  const { player } = getState();
  const ids = list.map((t) => t.id);
  const start = ids[Math.floor(Math.random() * ids.length)];
  const begin = () => api.play(start, ids);
  (player.shuffle ? begin() : api.shuffle(ids).then(begin)).catch(report);
}

export const updateConfig = (promise: Promise<ConfigView>, message?: string) =>
  promise.then((config) => {
    setState({ config });
    if (message) notify(message);
  }).catch(report);

export function toggleLike(id: string) {
  updateConfig(api.like(id));
}

export function newPlaylist(ids: string[] = []) {
  setState({
    prompt: {
      title: t("Nueva playlist", "New playlist"),
      input: true,
      confirm: t("Crear", "Create"),
      submit: (name) => updateConfig(api.playlist("create", { name, ids }), ids.length ? t("Playlist creada", "Playlist created") : undefined),
    },
  });
}

export function renamePlaylist(index: number) {
  const playlist = getState().config?.playlists[index];
  if (!playlist) return;
  setState({
    prompt: {
      title: t("Renombrar playlist", "Rename playlist"),
      input: true,
      value: playlist.name,
      confirm: t("Guardar", "Save"),
      submit: (name) => updateConfig(api.playlist("rename", { index, name })),
    },
  });
}

export function deletePlaylist(index: number) {
  const playlist = getState().config?.playlists[index];
  if (!playlist) return;
  setState({
    prompt: {
      title: t("Eliminar playlist", "Delete playlist"),
      message: t(`«${playlist.name}» se eliminará. Las canciones seguirán en tu biblioteca.`,
        `“${playlist.name}” will be deleted. The tracks stay in your library.`),
      confirm: t("Eliminar", "Delete"),
      danger: true,
      submit: async () => {
        await updateConfig(api.playlist("delete", { index }));
        navigate({ view: "playlists" });
      },
    },
  });
}

// ── "Edit details": custom title and cover for anything ──

export function editTrack(track: Track) {
  openDetails({
    key: `track:${track.id}`, kind: t("Canción", "Song"), title: track.title, original: track.original?.title ?? track.title,
    cover: trackCover(track, 480), hasCustomCover: !!custom(`track:${track.id}`)?.cover,
    track: {
      artists: artistsOf(track), album: track.album, album_artist: track.album_artist, year: track.year,
      number: track.number, edited: !!track.original,
    },
  });
}

export function editAlbum(album: string, artist: string) {
  openDetails({
    key: albumKey(album, artist), kind: t("Álbum", "Album"), title: albumLabel(album, artist), original: album,
    cover: albumCover(album, artist, 480), hasCustomCover: !!custom(albumKey(album, artist))?.cover,
  });
}

export function editArtist(name: string) {
  openDetails({
    key: `artist:${name}`, kind: t("Artista", "Artist"), title: artistLabel(name), original: name,
    cover: artistCover(name, 480), hasCustomCover: !!custom(`artist:${name}`)?.cover, round: true,
  });
}

export function editPlaylist(index: number) {
  const playlist = getState().config?.playlists[index];
  if (!playlist) return;
  openDetails({
    key: `playlist:${index}`, kind: t("Playlist", "Playlist"), title: playlist.name, original: playlist.name,
    cover: playlistCover(index, 480), hasCustomCover: !!playlist.cover,
  });
}

function openDetails(details: Details) {
  setState({ details, menu: null });
}

// ── Menus ──

export function trackMenu(track: Track, list: Track[], context?: { playlist?: number }): MenuItem[] {
  const { config } = getState();
  const liked = config?.liked.includes(track.id);
  const playlists = config?.playlists ?? [];
  const items: MenuItem[] = [
    { label: t("Reproducir", "Play"), action: () => playFrom(list, track.id) },
    { label: t("Reproducir después", "Play next"), action: () => api.enqueue([track.id], true).then(() => notify(t("Se reproducirá a continuación", "Playing next"))) },
    { label: t("Añadir a la cola", "Add to queue"), action: () => api.enqueue([track.id], false).then(() => notify(t("Añadida a la cola", "Added to queue"))) },
    { separator: true, label: "" },
    { label: liked ? t("Quitar de favoritos", "Remove from liked songs") : t("Añadir a favoritos", "Add to liked songs"), action: () => toggleLike(track.id) },
    {
      label: t("Añadir a playlist", "Add to playlist"),
      items: [
        { label: t("Nueva playlist…", "New playlist…"), action: () => newPlaylist([track.id]) },
        ...(playlists.length ? [{ separator: true, label: "" }] : []),
        ...playlists.map((p, index) => ({
          label: p.name,
          action: () => updateConfig(api.playlist("add", { index, ids: [track.id] }), t(`Añadida a ${p.name}`, `Added to ${p.name}`)),
        })),
      ],
    },
  ];
  if (context?.playlist !== undefined) {
    const index = context.playlist;
    items.push({ label: t("Quitar de esta playlist", "Remove from this playlist"), action: () => updateConfig(api.playlist("remove", { index, ids: [track.id] })) });
  }
  items.push(
    { label: t("Editar detalles…", "Edit details…"), action: () => editTrack(track) },
    { separator: true, label: "" },
    { label: t("Ir al álbum", "Go to album"), action: () => navigate({ view: "album", album: track.album, artist: albumArtist(track) }) },
    ...artistsOf(track).map((name) => ({ label: `${t("Ir a", "Go to")} ${artistLabel(name)}`, action: () => navigate({ view: "artist", name }) })),
  );
  return items;
}

export function collectionMenu(tracks: Track[], edit: () => void, extra: MenuItem[] = []): MenuItem[] {
  return [
    { label: t("Reproducir", "Play"), action: () => tracks[0] && playFrom(tracks, tracks[0].id) },
    { label: t("Reproducir en aleatorio", "Shuffle play"), action: () => shuffleList(tracks) },
    { label: t("Añadir a la cola", "Add to queue"), action: () => api.enqueue(tracks.map((t) => t.id), false).then(() => notify(t("Añadido a la cola", "Added to queue"))) },
    { separator: true, label: "" },
    { label: t("Editar detalles…", "Edit details…"), action: edit },
    ...extra,
  ];
}

export function openMenu(event: MouseEvent, items: MenuItem[]) {
  event.preventDefault();
  event.stopPropagation();
  setState({ menu: { x: event.clientX, y: event.clientY, items } });
}
