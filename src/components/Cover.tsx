import { useState } from "preact/hooks";
import { Icon, type IconName } from "./Icon";

/** Artwork served by the core, or a stable gradient placeholder when there is none. */
export function Cover({ src, seed, round = false, icon = "music", size = 300, class: extra = "" }: {
  src: string | null; seed: string; round?: boolean; icon?: IconName; size?: number; class?: string;
}) {
  const [failed, setFailed] = useState<string | null>(null);
  const showImage = src && failed !== src;
  let hash = 0;
  for (const char of seed) hash = (hash * 31 + char.charCodeAt(0)) >>> 0;
  const hue = hash % 360;
  return (
    <div class={`wf-cover${round ? " wf-cover-round" : ""} ${extra}`}
      style={showImage ? undefined : { background: `linear-gradient(135deg, hsl(${hue} 35% 30%), hsl(${(hue + 50) % 360} 40% 18%))` }}>
      {showImage
        // `loading` must be set before `src`, or the image loads eagerly.
        ? <img loading="lazy" decoding="async" alt="" draggable={false} src={src} onError={() => setFailed(src)} />
        : <span class="wf-cover-placeholder"><Icon name={icon} size={Math.max(16, Math.min(48, size / 5))} /></span>}
    </div>
  );
}
