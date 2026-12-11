import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "preact/hooks";
import { api } from "../api";
import {
  addDecoration, canRedo, canUndo, getDesign, redo, removeDecoration, resetDesign, setEditing, setLabel, undo,
  updateDecoration, updateElement,
} from "../design";
import { t, texts, useLanguage } from "../i18n";
import { getState, notify, setState, useStore, type MenuItem } from "../store";
import { Icon } from "./Icon";

const fail = (error: unknown) => notify(String(error), true);
const elementOf = (target: EventTarget | null) =>
  (target as HTMLElement | null)?.closest?.("[data-wf-el]") as HTMLElement | null;
const insideEditor = (target: EventTarget | null) => !!(target as HTMLElement | null)?.closest?.(".wf-inspector, .wf-modal-backdrop, .wf-menu-layer");
const find = (id: string) => document.querySelector(`[data-wf-el="${CSS.escape(id)}"]`) as HTMLElement | null;

/** Readable name for an element ID: "player.play" → "player · play". */
const label = (id: string) => id.replace(/[.:]/g, " · ");

export async function chooseIcon(id: string) {
  const file = await open({
    title: t("Elegir icono", "Choose icon"),
    filters: [{ name: t("Imágenes", "Images"), extensions: ["png", "svg", "webp", "gif", "jpg", "jpeg"] }],
  });
  if (typeof file !== "string") return;
  const stored = await api.importImage(file);
  updateElement(id, (style) => ({ ...style, icon: stored }));
}

export async function chooseDecoration() {
  const file = await open({
    title: t("Añadir imagen o GIF", "Add image or GIF"),
    filters: [{ name: t("Imágenes y GIF", "Images and GIFs"), extensions: ["gif", "webp", "png", "jpg", "jpeg", "svg"] }],
  });
  if (typeof file !== "string") return;
  const stored = await api.importImage(file);
  const id = addDecoration(stored);
  setState({ selected: `deco:${id}` });
}

const decorationOf = (id: string) => id.startsWith("deco:") ? getDesign().decorations.find((d) => `deco:${d.id}` === id) : undefined;

/** Options for one element, shown where it was right-clicked. */
function elementMenu(id: string): MenuItem[] {
  const style = getDesign().elements[id] ?? {};
  const decoration = decorationOf(id);
  const scale = style.scale ?? 1;
  const items: MenuItem[] = [];
  if (find(id)?.querySelector(".wf-icon")) {
    items.push({ label: t("Cambiar icono…", "Change icon…"), action: () => chooseIcon(id).catch(fail) });
    if (style.icon) items.push({ label: t("Icono original", "Original icon"), action: () => updateElement(id, (s) => ({ ...s, icon: undefined })) });
  }
  if (decoration) {
    items.push(
      { label: decoration.sync ? t("Dejar de seguir el BPM", "Stop following the BPM") : t("Seguir el BPM de la canción", "Follow the song's BPM"), action: () => updateDecoration(decoration.id, { sync: !decoration.sync }) },
      { label: decoration.behind ? t("Traer delante", "Bring to front") : t("Enviar detrás", "Send behind"), action: () => updateDecoration(decoration.id, { behind: !decoration.behind }) },
    );
  }
  items.push(
    { label: t("Más grande", "Larger"), action: () => updateElement(id, (s) => ({ ...s, scale: Math.min(3, scale + 0.1) })) },
    { label: t("Más pequeño", "Smaller"), action: () => updateElement(id, (s) => ({ ...s, scale: Math.max(0.3, scale - 0.1) })) },
    { label: style.hidden ? t("Mostrar", "Show") : t("Ocultar", "Hide"), action: () => updateElement(id, (s) => ({ ...s, hidden: !s.hidden })) },
    { label: t("Volver a su sitio", "Back to place"), action: () => updateElement(id, (s) => ({ ...s, x: undefined, y: undefined })) },
    { separator: true, label: "" },
    { label: t("Restablecer elemento", "Reset element"), action: () => updateElement(id, () => null) },
  );
  if (decoration) items.push({ label: t("Eliminar", "Delete"), danger: true, action: () => { removeDecoration(decoration.id); setState({ selected: null }); } });
  return items;
}

/** Pointer handling for customize mode: drag to move, click to select. */
function useEditPointer(editing: boolean) {
  useEffect(() => {
    if (!editing) return;
    let drag: { id: string; element: HTMLElement; startX: number; startY: number; x: number; y: number; moved: boolean } | null = null;
    const down = (event: PointerEvent) => {
      if (event.button !== 0 || insideEditor(event.target)) return;
      const element = elementOf(event.target);
      if (!element) return;
      event.preventDefault();
      event.stopPropagation();
      const id = element.dataset.wfEl!;
      const style = getDesign().elements[id] ?? {};
      drag = { id, element, startX: event.clientX, startY: event.clientY, x: style.x ?? 0, y: style.y ?? 0, moved: false };
      setState({ selected: id });
    };
    const move = (event: PointerEvent) => {
      if (!drag) return;
      const dx = event.clientX - drag.startX, dy = event.clientY - drag.startY;
      if (!drag.moved && Math.hypot(dx, dy) < 3) return;
      drag.moved = true;
      // Live preview; the design is committed on release.
      drag.element.style.translate = `${Math.round(drag.x + dx)}px ${Math.round(drag.y + dy)}px`;
    };
    const up = (event: PointerEvent) => {
      if (!drag) return;
      const { id, element, x, y, moved, startX, startY } = drag;
      drag = null;
      element.style.translate = "";
      if (moved) {
        updateElement(id, (style) => ({ ...style, x: Math.round(x + event.clientX - startX), y: Math.round(y + event.clientY - startY) }));
      }
    };
    // Buttons, links and inputs must not act while editing.
    const block = (event: Event) => {
      if (insideEditor(event.target) || !elementOf(event.target)) return;
      event.preventDefault();
      event.stopPropagation();
    };
    // Right-click: the element's options open at the cursor.
    const menu = (event: MouseEvent) => {
      if (insideEditor(event.target)) return;
      const element = elementOf(event.target);
      event.preventDefault();
      event.stopPropagation();
      if (!element) return;
      const id = element.dataset.wfEl!;
      setState({ selected: id, menu: { x: event.clientX, y: event.clientY, items: elementMenu(id) } });
    };
    addEventListener("pointerdown", down, true);
    addEventListener("pointermove", move, true);
    addEventListener("pointerup", up, true);
    addEventListener("contextmenu", menu, true);
    for (const type of ["click", "dblclick", "dragstart"]) addEventListener(type, block, true);
    return () => {
      removeEventListener("pointerdown", down, true);
      removeEventListener("pointermove", move, true);
      removeEventListener("pointerup", up, true);
      removeEventListener("contextmenu", menu, true);
      for (const type of ["click", "dblclick", "dragstart"]) removeEventListener(type, block, true);
    };
  }, [editing]);
}

/** Outline that follows the selected element. */
function Outline({ id }: { id: string }) {
  const [rect, setRect] = useState<DOMRect | null>(null);
  useEffect(() => {
    let frame = 0;
    const loop = () => {
      setRect(find(id)?.getBoundingClientRect() ?? null);
      frame = requestAnimationFrame(loop);
    };
    loop();
    return () => cancelAnimationFrame(frame);
  }, [id]);
  if (!rect) return null;
  return <div class="wf-edit-outline" style={{ left: `${rect.left - 3}px`, top: `${rect.top - 3}px`, width: `${rect.width + 6}px`, height: `${rect.height + 6}px` }} />;
}

/** Texts shown inside an element, matched against the registry of interface texts. */
function textsIn(id: string) {
  const content = find(id)?.innerText ?? "";
  const design = getDesign();
  const language = getState().config?.language;
  return [...texts.entries()].filter(([es, en]) => {
    const shown = design.labels[es] ?? (language !== "es" ? en : es);
    return shown.length > 1 && content.includes(shown);
  });
}

function Inspector() {
  useLanguage();
  const selected = useStore((s) => s.selected);
  const design = useStore((s) => s.config?.design);
  const [, refresh] = useState(0);
  const panel = useRef<HTMLDivElement>(null);
  void design;
  const style = selected ? getDesign().elements[selected] ?? {} : {};
  const element = selected ? find(selected) : null;
  const hasIcon = !!element?.querySelector(".wf-icon");
  const own = selected ? textsIn(selected) : [];
  const decoration = selected ? decorationOf(selected) : undefined;
  // Sit next to the selected element, where the user is working.
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  // Once dragged by its header, the panel stays where the user put it.
  const [pinned, setPinned] = useState<{ left: number; top: number } | null>(null);
  const dragPanel = (event: PointerEvent) => {
    if ((event.target as HTMLElement).closest("button")) return;
    const rect = panel.current!.getBoundingClientRect();
    const dx = event.clientX - rect.left, dy = event.clientY - rect.top;
    const move = (e: PointerEvent) => setPinned({
      left: Math.min(Math.max(0, e.clientX - dx), innerWidth - rect.width),
      top: Math.min(Math.max(0, e.clientY - dy), innerHeight - 60),
    });
    const up = () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    event.preventDefault();
  };
  useEffect(() => {
    if (!selected || pinned) return setPlace(null);
    let frame = 0;
    const follow = () => {
      frame = requestAnimationFrame(follow);
      const rect = find(selected)?.getBoundingClientRect();
      const size = panel.current?.getBoundingClientRect();
      if (!rect || !size) return;
      const width = size.width + 16;
      const left = rect.right + width < innerWidth ? rect.right + 12 : rect.left - width > 0 ? rect.left - width + 4 : innerWidth - width;
      const top = Math.min(Math.max(8, rect.top), innerHeight - size.height - 8);
      setPlace((p) => (p && Math.abs(p.left - left) < 1 && Math.abs(p.top - top) < 1 ? p : { left, top }));
    };
    follow();
    return () => cancelAnimationFrame(frame);
  }, [selected, !!pinned]);

  const nudge = (dx: number, dy: number) =>
    selected && updateElement(selected, (s) => ({ ...s, x: (s.x ?? 0) + dx, y: (s.y ?? 0) + dy }));

  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (event.target instanceof Element && event.target.matches("input, textarea")) return;
      const step = event.shiftKey ? 10 : 1;
      const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
      if (moves[event.key] && !event.ctrlKey && getState().selected) {
        event.preventDefault();
        event.stopPropagation();
        nudge(...moves[event.key]);
      } else if (event.key === "Delete" && getState().selected) {
        event.preventDefault();
        const id = getState().selected!;
        const deco = decorationOf(id);
        if (deco) {
          removeDecoration(deco.id);
          setState({ selected: null });
        } else updateElement(id, (s) => ({ ...s, hidden: !s.hidden }));
      } else if (event.key === "Escape") {
        if (getState().selected) setState({ selected: null });
        else setEditing(false);
      }
      refresh((n) => n + 1);
    };
    addEventListener("keydown", keys, true);
    return () => removeEventListener("keydown", keys, true);
  });

  return (
    <div class="wf-inspector" ref={panel} role="dialog" aria-label={t("Personalizar", "Customize")}
      style={(pinned ?? place) ? { left: `${(pinned ?? place)!.left}px`, top: `${(pinned ?? place)!.top}px`, right: "auto", bottom: "auto" } : undefined}>
      <div class="wf-inspector-head" onPointerDown={dragPanel} title={t("Arrastra para mover el panel", "Drag to move the panel")}>
        <strong>{t("Personalizar", "Customize")}</strong>
        <div class="wf-row">
          <button class="wf-icon-button" title={t("Deshacer · Ctrl+Z", "Undo · Ctrl+Z")} disabled={!canUndo()} onClick={() => { undo(); refresh((n) => n + 1); }}>
            <Icon name="undo" size={18} />
          </button>
          <button class="wf-icon-button" title={t("Rehacer · Ctrl+Shift+Z", "Redo · Ctrl+Shift+Z")} disabled={!canRedo()} onClick={() => { redo(); refresh((n) => n + 1); }}>
            <Icon name="redo" size={18} />
          </button>
          <button class="wf-button wf-primary wf-small" onClick={() => setEditing(false)}>{t("Listo", "Done")}</button>
        </div>
      </div>
      {!selected ? (
        <p class="wf-muted">{t("Haz clic en cualquier elemento para seleccionarlo. Arrástralo para moverlo.",
          "Click any element to select it. Drag it to move it.")}</p>
      ) : (
        <div class="wf-inspector-body">
          <div class="wf-inspector-name" title={selected}>{label(selected)}</div>
          <div class="wf-row">
            {element?.parentElement?.closest("[data-wf-el]") && (
              <button class="wf-button wf-small" onClick={() => setState({ selected: (element.parentElement!.closest("[data-wf-el]") as HTMLElement).dataset.wfEl! })}>
                {t("Seleccionar contenedor", "Select container")}
              </button>
            )}
            <button class="wf-button wf-small" onClick={() => updateElement(selected, (s) => ({ ...s, hidden: !s.hidden }))}>
              {style.hidden ? t("Mostrar", "Show") : t("Ocultar", "Hide")}
            </button>
          </div>
          <label class="wf-field">
            <span>{t("Tamaño", "Size")} · {Math.round((style.scale ?? 1) * 100)}%</span>
            <input type="range" min="0.4" max="2.5" step="0.05" value={style.scale ?? 1}
              onChange={(e) => updateElement(selected, (s) => ({ ...s, scale: Number((e.target as HTMLInputElement).value) }))} />
          </label>
          <div class="wf-field">
            <span>{t("Posición", "Position")} · {style.x ?? 0}, {style.y ?? 0}</span>
            <div class="wf-row">
              <button class="wf-button wf-small" onClick={() => updateElement(selected, (s) => ({ ...s, x: undefined, y: undefined }))}>
                {t("Volver a su sitio", "Back to place")}
              </button>
            </div>
          </div>
          {hasIcon && (
            <div class="wf-field">
              <span>{t("Icono", "Icon")}</span>
              <div class="wf-row">
                <button class="wf-button wf-small" onClick={() => chooseIcon(selected).catch(fail)}>{t("Cambiar icono…", "Change icon…")}</button>
                {style.icon && (
                  <button class="wf-button wf-small" onClick={() => updateElement(selected, (s) => ({ ...s, icon: undefined }))}>
                    {t("Icono original", "Original icon")}
                  </button>
                )}
              </div>
            </div>
          )}
          {decoration && (
            <div class="wf-field">
              <span>{t("Animación", "Animation")}</span>
              <label class="wf-toggle-row">
                <span>{t("Seguir el BPM de la canción", "Follow the song's BPM")}</span>
                <input type="checkbox" class="wf-toggle" checked={decoration.sync} onChange={() => updateDecoration(decoration.id, { sync: !decoration.sync })} />
              </label>
              <label class="wf-field">
                <span>{t("Pulsos por vuelta", "Beats per loop")} · {decoration.beats}</span>
                <input type="range" min="0.5" max="16" step="0.5" value={decoration.beats}
                  onChange={(e) => updateDecoration(decoration.id, { beats: Number((e.target as HTMLInputElement).value) })} />
              </label>
              <label class="wf-toggle-row">
                <span>{t("Detrás de la interfaz", "Behind the interface")}</span>
                <input type="checkbox" class="wf-toggle" checked={!!decoration.behind} onChange={() => updateDecoration(decoration.id, { behind: !decoration.behind })} />
              </label>
              <button class="wf-button wf-small wf-danger-text" onClick={() => { removeDecoration(decoration.id); setState({ selected: null }); }}>
                {t("Eliminar imagen", "Delete image")}
              </button>
            </div>
          )}
          {own.length > 0 && (
            <div class="wf-field">
              <span>{t("Textos", "Texts")}</span>
              {own.map(([es, en]) => <TextEditor key={es} source={es} english={en} />)}
            </div>
          )}
          <button class="wf-button wf-small" onClick={() => updateElement(selected, () => null)}>
            {t("Restablecer elemento", "Reset element")}
          </button>
        </div>
      )}
      <div class="wf-inspector-foot">
        <button class="wf-button wf-small" onClick={() => chooseDecoration().catch(fail)}>
          <Icon name="image" size={16} /> {t("Añadir imagen o GIF…", "Add image or GIF…")}
        </button>
        <button class="wf-button wf-small wf-danger-text" onClick={() => setState({
          prompt: {
            title: t("Restablecer diseño", "Reset design"),
            message: t("Se quitarán todas las posiciones, iconos y textos personalizados. Podrás deshacerlo con Ctrl+Z.",
              "All custom positions, icons and texts will be removed. You can undo it with Ctrl+Z."),
            confirm: t("Restablecer", "Reset"),
            danger: true,
            submit: () => resetDesign(),
          },
        })}>{t("Restablecer todo", "Reset everything")}</button>
        <small class="wf-muted">{t("Arrastrar: mover · Clic derecho: opciones · Flechas: ajustar · Supr: ocultar · Esc: salir",
          "Drag: move · Right-click: options · Arrows: nudge · Delete: hide · Esc: exit")}</small>
      </div>
    </div>
  );
}

export function TextEditor({ source, english }: { source: string; english: string }) {
  const current = getDesign().labels[source] ?? "";
  const [value, setValue] = useState(current);
  useEffect(() => setValue(current), [current]);
  const language = getState().config?.language;
  return (
    <input class="wf-input wf-small" value={value} placeholder={language !== "es" ? english : source}
      onInput={(e) => setValue((e.target as HTMLInputElement).value)}
      onBlur={() => value !== current && setLabel(source, value)}
      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()} />
  );
}

export function EditMode() {
  const editing = useStore((s) => s.editing);
  const selected = useStore((s) => s.selected);
  useEditPointer(editing);
  if (!editing) return null;
  return (
    <>
      <div class="wf-edit-banner">{t("MODO PERSONALIZACIÓN", "CUSTOMIZE MODE")}</div>
      {selected && <Outline id={selected} />}
      <Inspector />
    </>
  );
}
