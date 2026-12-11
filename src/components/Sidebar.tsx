import { useLanguage, t } from "../i18n";
import { deletePlaylist, editPlaylist, newPlaylist, openMenu, renamePlaylist } from "../library";
import { navigate, useStore, type Route } from "../store";
import { Icon, type IconName } from "./Icon";

const ITEMS: { view: Route["view"]; icon: IconName; es: string; en: string }[] = [
  { view: "home", icon: "home", es: "Inicio", en: "Home" },
  { view: "songs", icon: "music", es: "Canciones", en: "Songs" },
  { view: "albums", icon: "album", es: "Álbumes", en: "Albums" },
  { view: "artists", icon: "artist", es: "Artistas", en: "Artists" },
  { view: "playlists", icon: "playlist", es: "Playlists", en: "Playlists" },
  { view: "liked", icon: "heart", es: "Favoritos", en: "Liked songs" },
  { view: "recent", icon: "clock", es: "Recientes", en: "Recently played" },
  { view: "stats", icon: "chart", es: "Estadísticas", en: "Stats" },
];

export function Sidebar() {
  useLanguage();
  const route = useStore((s) => s.route);
  const playlists = useStore((s) => s.config?.playlists ?? []);
  const active = (view: Route["view"]) =>
    route.view === view ||
    (view === "albums" && route.view === "album") ||
    (view === "artists" && route.view === "artist");
  return (
    <nav class="wf-sidebar Root__nav-bar main-yourLibraryX-libraryContainer YourLibraryX" data-wf-el="sidebar" aria-label={t("Biblioteca", "Library")}>
      <div class="wf-brand" data-wf-el="sidebar.brand">
        <img src="/wallfy.svg" alt="" width="28" height="28" />
        <span>Wallfy</span>
      </div>
      <ul class="wf-nav main-navBar-mainNav main-yourLibraryX-entryPoints">
        {ITEMS.map((item) => (
          <li key={item.view} class="main-navBar-navBarItem">
            <button class={`wf-nav-item main-navBar-navBarLink link-subtle${active(item.view) ? " wf-active main-navBar-navBarLinkActive active" : ""}`} data-view={item.view} data-wf-el={`nav.${item.view}`}
              onClick={() => navigate({ view: item.view } as Route)}>
              <Icon name={item.icon} />
              <span>{t(item.es, item.en)}</span>
            </button>
          </li>
        ))}
      </ul>
      <div class="wf-sidebar-section main-yourLibraryX-header" data-wf-el="sidebar.playlists">
        <span>{t("Tus playlists", "Your playlists")}</span>
        <button class="wf-icon-button" title={t("Crear playlist", "Create playlist")} onClick={() => newPlaylist()}>
          <Icon name="plus" size={18} />
        </button>
      </div>
      <ul class="wf-sidebar-playlists main-rootlist-wrapper main-yourLibraryX-libraryRootlist">
        {playlists.map((playlist, index) => (
          <li key={`${index}-${playlist.name}`} class="main-yourLibraryX-listItem">
            <button
              class={`wf-nav-item wf-nav-playlist main-rootlist-rootlistItemLink${route.view === "playlist" && route.index === index ? " wf-active main-rootlist-rootlistItemLinkActive" : ""}`}
              onClick={() => navigate({ view: "playlist", index })}
              onContextMenu={(e) => openMenu(e, [
                { label: t("Renombrar", "Rename"), action: () => renamePlaylist(index) },
                { label: t("Cambiar portada…", "Change cover…"), action: () => editPlaylist(index) },
                { label: t("Eliminar", "Delete"), danger: true, action: () => deletePlaylist(index) },
              ])}>
              <span>{playlist.name}</span>
              <small>{playlist.tracks.length}</small>
            </button>
          </li>
        ))}
      </ul>
      <button class={`wf-nav-item wf-nav-settings${route.view === "settings" ? " wf-active" : ""}`} data-wf-el="nav.settings"
        onClick={() => navigate({ view: "settings" })}>
        <Icon name="settings" />
        <span>{t("Ajustes", "Settings")}</span>
      </button>
    </nav>
  );
}
