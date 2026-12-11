import type { ComponentChildren } from "preact";
import type { Track } from "../api";
import { CardGrid, type CardData } from "../components/CardGrid";
import { Cover } from "../components/Cover";
import { Icon } from "../components/Icon";
import { TrackList } from "../components/TrackList";
import { t } from "../i18n";
import { albumArtist, albums, artists, caption, editTrack, openMenu, playFrom, trackCover, trackMenu, trackTitle, tracksFor } from "../library";
import { navigate, type Route } from "../store";
import { albumCard, artistCard, playlistCard, useLibrary, Welcome } from "./Views";

/** Stable pseudo-random order that changes once a day. */
function daily<T>(items: T[], salt: string): T[] {
  const day = new Date().toISOString().slice(0, 10);
  const score = (text: string) => {
    let h = 2166136261;
    for (const c of `${day}${salt}${text}`) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
    return h >>> 0;
  };
  return items.map((item, i) => ({ item, s: score(String(i)) })).sort((a, b) => a.s - b.s).map((x) => x.item);
}

function Shelf({ id, title, view, children }: { id: string; title: string; view?: Route; children: ComponentChildren }) {
  return (
    <section class="wf-home-section main-shelf-shelf" data-wf-el={`home.${id}`}>
      <div class="wf-home-head">
        <h2>{title}</h2>
        {view && <button class="wf-link" onClick={() => navigate(view)}>{t("Ver todo", "Show all")}</button>}
      </div>
      {children}
    </section>
  );
}

function greeting() {
  const hour = new Date().getHours();
  if (hour < 6) return t("Buenas noches", "Good night");
  if (hour < 12) return t("Buenos días", "Good morning");
  if (hour < 20) return t("Buenas tardes", "Good afternoon");
  return t("Buenas noches", "Good evening");
}

function QuickTile({ title, cover, seed, icon, round, onOpen, onPlay }: {
  title: string; cover: string | null; seed: string; icon: "heartFilled" | "album" | "artist" | "playlist" | "clock";
  round?: boolean; onOpen: () => void; onPlay?: () => void;
}) {
  return (
    <div class="wf-quick view-homeShortcutsGrid-shortcut" role="button" tabIndex={0} onClick={onOpen} onKeyDown={(e) => e.key === "Enter" && onOpen()}>
      <Cover src={cover} seed={seed} icon={icon} round={round} size={120} />
      <span>{title}</span>
      {onPlay && (
        <button class="wf-card-play wf-quick-play" title={t("Reproducir", "Play")} onClick={(e) => { e.stopPropagation(); onPlay(); }}>
          <Icon name="play" size={18} />
        </button>
      )}
    </div>
  );
}

export function Home() {
  const { tracks, config } = useLibrary();
  if (!config?.folder && tracks.length === 0) return <Welcome />;
  const recent = tracksFor(config?.recent ?? []);
  const liked = tracksFor(config?.liked ?? []);
  const allAlbums = albums();
  const allArtists = artists();

  // Albums and artists from recent listening first, then the rest of the library.
  const recentAlbums = new Set(recent.map((t) => `${t.album}\u0000${albumArtist(t)}`));
  const albumList = [
    ...allAlbums.filter((a) => recentAlbums.has(a.key)),
    ...daily(allAlbums.filter((a) => !recentAlbums.has(a.key)), "albums"),
  ].slice(0, 14);
  const plays = new Map<string, number>();
  for (const track of recent) for (const name of track.artists) plays.set(name, (plays.get(name) ?? 0) + 1);
  const artistList = [...allArtists]
    .sort((a, b) => (plays.get(b.name) ?? 0) - (plays.get(a.name) ?? 0) || b.tracks.length - a.tracks.length)
    .slice(0, 14);
  const discover = daily(tracks.filter((t) => !recent.includes(t)), "songs").slice(0, 8);
  const recentCards: CardData[] = recent.slice(0, 14).map((track: Track) => ({
    key: track.id,
    title: trackTitle(track),
    subtitle: caption(track),
    cover: trackCover(track),
    icon: "music",
    open: () => playFrom(recent, track.id),
    play: () => playFrom(recent, track.id),
    menu: (e: MouseEvent) => openMenu(e, [...trackMenu(track, recent), { label: t("Cambiar portada y título…", "Change cover and title…"), action: () => editTrack(track) }]),
  }));
  const playlists = (config?.playlists ?? []).map((_, i) => playlistCard(i)).filter((c): c is CardData => !!c);

  const header = (
    <>
      <h1 class="wf-home-greeting main-home-homeHeader" data-wf-el="home.greeting">{greeting()}</h1>
      <div class="wf-quick-grid view-homeShortcutsGrid-shortcuts" data-wf-el="home.quick">
        <QuickTile title={t("Favoritos", "Liked songs")} cover={null} seed="liked" icon="heartFilled"
          onOpen={() => navigate({ view: "liked" })} onPlay={liked.length ? () => playFrom(liked, liked[0].id) : undefined} />
        <QuickTile title={t("Recientes", "Recently played")} cover={null} seed="recent" icon="clock"
          onOpen={() => navigate({ view: "recent" })} onPlay={recent.length ? () => playFrom(recent, recent[0].id) : undefined} />
        {playlists.slice(0, 2).map((p) => <QuickTile key={p.key} title={p.title} cover={p.cover} seed={p.title} icon="playlist" onOpen={p.open} onPlay={p.play} />)}
        {albumList.slice(0, 4).map((album) => {
          const card = albumCard(album);
          return <QuickTile key={card.key} title={card.title} cover={card.cover} seed={card.title} icon="album" onOpen={card.open} onPlay={card.play} />;
        })}
      </div>
      {recentCards.length > 0 && (
        <Shelf id="recent" title={t("Escuchado recientemente", "Recently played")} view={{ view: "recent" }}>
          <CardGrid cards={recentCards} embedded shelf />
        </Shelf>
      )}
      {playlists.length > 0 && (
        <Shelf id="playlists" title={t("Tus playlists", "Your playlists")} view={{ view: "playlists" }}>
          <CardGrid cards={playlists} embedded shelf />
        </Shelf>
      )}
      <Shelf id="albums" title={t("Álbumes", "Albums")} view={{ view: "albums" }}>
        <CardGrid cards={albumList.map(albumCard)} embedded shelf />
      </Shelf>
      <Shelf id="artists" title={t("Artistas", "Artists")} view={{ view: "artists" }}>
        <CardGrid cards={artistList.map(artistCard)} embedded shelf />
      </Shelf>
      <div class="wf-home-head" data-wf-el="home.songs">
        <h2>{t("Descubre en tu biblioteca", "Discover in your library")}</h2>
        <button class="wf-link" onClick={() => navigate({ view: "songs" })}>{t("Ver todo", "Show all")}</button>
      </div>
    </>
  );
  return <TrackList tracks={discover} header={header} empty={t("Tu biblioteca está vacía.", "Your library is empty.")} />;
}
