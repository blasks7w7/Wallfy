import { useState } from "preact/hooks";
import { api } from "../api";
import { t, useLanguage } from "../i18n";
import { caption, openMenu, trackCover, tracksFor, trackTitle } from "../library";
import { notify, setState, useStore } from "../store";
import { Cover } from "./Cover";
import { Icon } from "./Icon";

const fail = (error: unknown) => notify(String(error), true);

/** "Now playing" and "Up next". Rows can be dragged to reorder. */
export function QueuePanel() {
  useLanguage();
  const version = useStore((s) => s.player.queue_version);
  const current = useStore((s) => (s.player.current ? s.byId.get(s.player.current) ?? null : null));
  const ids = useStore((s) => s.queue);
  const tracksVersion = useStore((s) => s.tracks);
  const [drag, setDrag] = useState<{ from: number; over: number } | null>(null);

  void version;

  const upcoming = tracksFor(ids);
  void tracksVersion;

  return (
    <aside class="wf-panel wf-queue Root__right-sidebar" data-wf-el="queue" aria-label={t("Cola", "Queue")}>
      <div class="wf-panel-head">
        <h2>{t("Cola", "Queue")}</h2>
        <button class="wf-icon-button" title={t("Cerrar", "Close")} onClick={() => setState({ panel: null })}>
          <Icon name="close" size={18} />
        </button>
      </div>
      <div class="wf-panel-body">
        <h3>{t("Reproduciendo", "Now playing")}</h3>
        {current ? (
          <div class="wf-queue-row wf-playing">
            <Cover src={trackCover(current, 80)} seed={current.album} size={80} />
            <div class="wf-queue-text"><span>{trackTitle(current)}</span><small>{caption(current)}</small></div>
          </div>
        ) : <p class="wf-muted">{t("Nada en reproducción", "Nothing playing")}</p>}
        <h3>{t("A continuación", "Up next")}</h3>
        {upcoming.length === 0 && <p class="wf-muted">{t("La cola está vacía", "Your queue is empty")}</p>}
        <ol class="wf-queue-list">
          {upcoming.map((track, index) => (
            <li key={`${index}-${track.id}`}
              class={`wf-queue-row${drag?.over === index && drag.from !== index ? " wf-drop-target" : ""}`}
              draggable
              onDragStart={(e) => { e.dataTransfer?.setData("text/plain", String(index)); setDrag({ from: index, over: index }); }}
              onDragOver={(e) => { e.preventDefault(); if (drag && drag.over !== index) setDrag({ ...drag, over: index }); }}
              onDragEnd={() => setDrag(null)}
              onDrop={(e) => {
                e.preventDefault();
                if (drag && drag.from !== index) api.queueMove(drag.from, index).catch(fail);
                setDrag(null);
              }}
              onDblClick={() => api.control("queue-play", index).catch(fail)}
              onContextMenu={(e) => openMenu(e, [
                { label: t("Reproducir ahora", "Play now"), action: () => api.control("queue-play", index).catch(fail) },
                { label: t("Reproducir después", "Play next"), action: () => api.queueMove(index, 0).catch(fail) },
                { label: t("Quitar de la cola", "Remove from queue"), danger: true, action: () => api.control("queue-remove", index).catch(fail) },
              ])}>
              <Cover src={trackCover(track, 80)} seed={track.album} size={80} />
              <div class="wf-queue-text"><span>{trackTitle(track)}</span><small>{caption(track)}</small></div>
              <button class="wf-icon-button wf-queue-remove" title={t("Quitar de la cola", "Remove from queue")}
                onClick={() => api.control("queue-remove", index).catch(fail)}>
                <Icon name="close" size={16} />
              </button>
            </li>
          ))}
        </ol>
      </div>
    </aside>
  );
}
