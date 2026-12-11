import type { ComponentChildren } from "preact";
import { t } from "../i18n";
import { Cover } from "./Cover";
import { Icon, type IconName } from "./Icon";

export interface CardData {
  key: string;
  /** Stable element ID for customize mode. */
  el?: string;
  title: string;
  subtitle: string;
  cover: string | null;
  round?: boolean;
  icon?: IconName;
  open: () => void;
  play?: () => void;
  menu?: (event: MouseEvent) => void;
}

export function CardGrid({ cards, header, empty, embedded = false, shelf = false }: {
  cards: CardData[]; header?: ComponentChildren; empty?: ComponentChildren; embedded?: boolean;
  /** One scrollable row instead of a wrapping grid. */
  shelf?: boolean;
}) {
  const grid = cards.length === 0 && empty
    ? <div class="wf-empty">{empty}</div>
    : (
      <div class={shelf ? "wf-shelf main-shelf-shelf main-gridContainer-gridContainer" : "wf-grid main-gridContainer-gridContainer"}>
        {cards.map((card) => (
          <div key={card.key} class={`wf-card main-card-card${card.round ? " wf-card-round" : ""}`} role="button" tabIndex={0} data-wf-el={card.el}
            onClick={card.open} onKeyDown={(e) => e.key === "Enter" && card.open()} onContextMenu={card.menu}>
            <div class="wf-card-art main-card-imageContainer main-cardImage-imageWrapper">
              <Cover src={card.cover} seed={card.title} round={card.round} icon={card.icon} />
              {card.play && (
                <button class="wf-card-play main-card-PlayButtonContainer main-playButton-PlayButton" title={t("Reproducir", "Play")}
                  onClick={(e) => { e.stopPropagation(); card.play!(); }}>
                  <Icon name="play" size={22} />
                </button>
              )}
            </div>
            <div class="wf-card-title main-cardHeader-text main-type-balladBold" title={card.title}>{card.title}</div>
            <div class="wf-card-subtitle main-cardSubHeader-root" title={card.subtitle}>{card.subtitle}</div>
          </div>
        ))}
      </div>
    );
  if (embedded) return grid;
  return <div class="wf-scroll main-view-container__scroll-node contentSpacing">{header}{grid}</div>;
}
