import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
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

const MIN_CARD = 168;
const GAP = 8;
/** Card padding (12 × 2) + art margin (10) + title and subtitle lines. */
const CARD_EXTRA = 24 + 10 + 44;
/** Larger collections render only the rows on screen. */
const VIRTUAL_FROM = 48;
const OVERSCAN_ROWS = 2;

function Card({ card, height }: { card: CardData; height?: number }) {
  return (
    <div class={`wf-card main-card-card${card.round ? " wf-card-round" : ""}`} role="button" tabIndex={0} data-wf-el={card.el}
      style={height ? { height: `${height}px` } : undefined}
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
  );
}

/** A wrapping grid that only mounts the rows near the visible part of its scroller. */
function VirtualGrid({ cards }: { cards: CardData[] }) {
  const grid = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ width: 800, top: 0, height: 1000 });
  useEffect(() => {
    const element = grid.current!;
    const scroller = element.closest(".wf-scroll") as HTMLElement | null;
    if (!scroller) return;
    const measure = () => {
      const offset = element.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      setView({ width: element.clientWidth, top: scroller.scrollTop - offset, height: scroller.clientHeight });
    };
    measure();
    scroller.addEventListener("scroll", measure, { passive: true });
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    observer.observe(scroller);
    return () => {
      scroller.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, []);
  const columns = Math.max(1, Math.floor((view.width + GAP) / (MIN_CARD + GAP)));
  const cardWidth = (view.width - GAP * (columns - 1)) / columns;
  const rowHeight = Math.round(cardWidth - 24 + CARD_EXTRA);
  const rows = Math.ceil(cards.length / columns);
  const first = Math.max(0, Math.floor(view.top / (rowHeight + GAP)) - OVERSCAN_ROWS);
  const last = Math.min(rows, Math.ceil((view.top + view.height) / (rowHeight + GAP)) + OVERSCAN_ROWS);
  const visible = [];
  for (let row = first; row < last; row++) {
    visible.push(
      <div key={row} class="wf-grid-row" style={{
        transform: `translateY(${row * (rowHeight + GAP)}px)`,
        gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
      }}>
        {cards.slice(row * columns, row * columns + columns).map((card) => <Card key={card.key} card={card} height={rowHeight} />)}
      </div>,
    );
  }
  return (
    <div ref={grid} class="wf-grid wf-grid-virtual main-gridContainer-gridContainer"
      style={{ height: `${Math.max(0, rows * (rowHeight + GAP) - GAP)}px` }}>
      {visible}
    </div>
  );
}

export function CardGrid({ cards, header, empty, embedded = false, shelf = false }: {
  cards: CardData[]; header?: ComponentChildren; empty?: ComponentChildren; embedded?: boolean;
  /** One scrollable row instead of a wrapping grid. */
  shelf?: boolean;
}) {
  const grid = cards.length === 0 && empty
    ? <div class="wf-empty">{empty}</div>
    : !shelf && cards.length >= VIRTUAL_FROM
      ? <VirtualGrid cards={cards} />
      : (
        <div class={shelf ? "wf-shelf main-shelf-shelf main-gridContainer-gridContainer" : "wf-grid main-gridContainer-gridContainer"}>
          {cards.map((card) => <Card key={card.key} card={card} />)}
        </div>
      );
  if (embedded) return grid;
  return <div class="wf-scroll main-view-container__scroll-node contentSpacing">{header}{grid}</div>;
}
