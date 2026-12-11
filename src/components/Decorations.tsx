// Images and GIFs placed on the interface. Animated ones are drawn from a sprite sheet
// so each loop can follow the song's tempo (Wallfy 1's BPM sync): paused music freezes
// them, seeking moves them with the song.
import { useEffect, useRef, useState } from "preact/hooks";
import { api, covers, type Sprite } from "../api";
import { getDesign, type Decoration } from "../design";
import { getState, livePosition, useStore } from "../store";

const animated = (path: string) => /\.(gif|webp)$/i.test(path);
const sprites = new Map<string, Promise<Sprite | null>>();

function spriteFor(path: string) {
  let entry = sprites.get(path);
  if (!entry) {
    entry = api.sprite(path).catch(() => null);
    sprites.set(path, entry);
  }
  return entry;
}

/** Fraction (0…1) of the current loop. */
export function loopPhase(sprite: Pick<Sprite, "duration">, sync: boolean, beats: number) {
  const { tempo, player } = getState();
  const bpm = tempo && tempo.id === player.current ? tempo.bpm : null;
  if (sync && bpm && player.current) {
    const seconds = livePosition() - (tempo?.offset ?? 0);
    return (((seconds * bpm) / 60 / Math.max(0.25, beats)) % 1 + 1) % 1;
  }
  return ((performance.now() / Math.max(20, sprite.duration)) % 1 + 1) % 1;
}

function Item({ decoration }: { decoration: Decoration }) {
  const box = useRef<HTMLDivElement>(null);
  const [sprite, setSprite] = useState<Sprite | null>(null);
  const isAnimated = animated(decoration.path);
  useEffect(() => {
    if (isAnimated) spriteFor(decoration.path).then(setSprite);
  }, [decoration.path]);
  useEffect(() => {
    if (!sprite) return;
    let frame = 0;
    let lastIndex = -1;
    const rows = Math.ceil(sprite.frames / sprite.columns);
    const loop = () => {
      frame = requestAnimationFrame(loop);
      const current = getDesign().decorations.find((d) => d.id === decoration.id) ?? decoration;
      const index = Math.min(sprite.frames - 1, Math.floor(loopPhase(sprite, current.sync, current.beats) * sprite.frames));
      if (index === lastIndex || !box.current) return;
      lastIndex = index;
      const column = index % sprite.columns, row = Math.floor(index / sprite.columns);
      box.current.style.backgroundPosition =
        `${sprite.columns > 1 ? (column / (sprite.columns - 1)) * 100 : 0}% ${rows > 1 ? (row / (rows - 1)) * 100 : 0}%`;
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, [sprite]);
  const aspect = sprite ? sprite.height / sprite.width : undefined;
  return (
    <div class="wf-decoration" data-wf-el={`deco:${decoration.id}`} style={{ width: `${decoration.width}px` }}>
      {isAnimated ? (
        sprite && (
          <div ref={box} class="wf-decoration-sprite" style={{
            aspectRatio: `${1 / (aspect ?? 1)}`,
            backgroundImage: `url("${covers.file(sprite.sheet)}")`,
            backgroundSize: `${sprite.columns * 100}% ${Math.ceil(sprite.frames / sprite.columns) * 100}%`,
          }} />
        )
      ) : (
        <img src={covers.file(decoration.path)} alt="" draggable={false} />
      )}
    </div>
  );
}

export function Decorations({ behind }: { behind: boolean }) {
  useStore((s) => s.config?.design);
  const items = getDesign().decorations.filter((d) => !!d.behind === behind);
  if (!items.length) return null;
  return (
    <div class={`wf-decorations${behind ? " wf-behind" : ""}`}>
      {items.map((decoration) => <Item key={decoration.id} decoration={decoration} />)}
    </div>
  );
}

/** Whether anything on screen needs the current song's tempo. */
export const needsTempo = () => getDesign().decorations.some((d) => d.sync && animated(d.path));
