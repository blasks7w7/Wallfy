import type { ComponentChildren } from "preact";
import { api, type Track } from "../api";
import { t } from "../i18n";
import { playFrom, shuffleList } from "../library";
import { getState, useStore } from "../store";
import { Cover } from "./Cover";
import { Icon, type IconName } from "./Icon";

/** Page header with artwork and the big play / shuffle buttons. */
export function PageHeader({ kind, title, details, cover, round, icon, tracks, actions, compact, onEdit }: {
  kind: string;
  title: string;
  details?: ComponentChildren;
  cover?: string | null;
  round?: boolean;
  icon?: IconName;
  tracks: Track[];
  actions?: ComponentChildren;
  compact?: boolean;
  /** Opens "Edit details" when the artwork or title is clicked. */
  onEdit?: () => void;
}) {
  const current = useStore((s) => s.player.current);
  const playing = useStore((s) => s.player.playing && !s.player.paused);
  const shuffle = useStore((s) => s.player.shuffle);
  const ownsPlayback = current !== null && tracks.some((track) => track.id === current);
  const play = () => {
    if (ownsPlayback) api.control("toggle");
    else if (tracks.length) {
      const first = getState().player.shuffle ? tracks[Math.floor(Math.random() * tracks.length)] : tracks[0];
      playFrom(tracks, first.id);
    }
  };
  return (
    <header class={`wf-page-header main-entityHeader-container main-entityHeader-nonWrapped${compact ? " wf-page-header-compact" : ""}`} data-wf-el="page.header">
      {!compact && (
        <button class="wf-page-cover-button main-entityHeader-imageContainer main-entityHeader-image" data-wf-el="page.cover" disabled={!onEdit} onClick={onEdit}
          title={onEdit ? t("Cambiar portada y título", "Change cover and title") : undefined}>
          <Cover src={cover ?? null} seed={title} round={round} icon={icon} size={480} class="wf-page-cover" />
          {onEdit && <span class="wf-page-cover-edit"><Icon name="edit" size={28} /></span>}
        </button>
      )}
      <div class="wf-page-info main-entityHeader-headerText">
        <span class="wf-page-kind main-entityHeader-subtitle" data-wf-el="page.kind">{kind}</span>
        <h1 class={`wf-page-title main-entityHeader-title${onEdit ? " wf-editable" : ""}`} data-wf-el="page.title" onClick={onEdit}>{title}</h1>
        {details && <div class="wf-page-details main-entityHeader-metaData main-entityHeader-metaDataText" data-wf-el="page.details">{details}</div>}
        <div class="wf-page-actions main-actionBar-ActionBar main-actionBar-ActionBarRow" data-wf-el="page.actions">
          <button class="wf-play-big main-playButton-PlayButton main-playButton-primary" data-wf-el="page.play" disabled={!tracks.length} onClick={play}
            title={ownsPlayback && playing ? t("Pausar", "Pause") : t("Reproducir", "Play")}>
            <Icon name={ownsPlayback && playing ? "pause" : "play"} size={26} />
          </button>
          <button class={`wf-icon-button wf-large${shuffle ? " wf-active" : ""}`} data-wf-el="page.shuffle" disabled={!tracks.length}
            title={t("Reproducir en aleatorio", "Shuffle play")} onClick={() => shuffleList(tracks)}>
            <Icon name="shuffle" size={24} />
          </button>
          {actions}
        </div>
      </div>
    </header>
  );
}
