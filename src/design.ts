// Customize mode: every element marked with `data-wf-el="<id>"` can be moved, scaled,
// hidden or given a custom icon. The design is stored in the core config and applied
// through one generated stylesheet, so components need no special code.
import { api, covers } from "./api";
import { getState, notify, setState } from "./store";

export interface ElementStyle {
  x?: number;
  y?: number;
  scale?: number;
  hidden?: boolean;
  /** Imported image (path inside Wallfy's folder) that replaces the element's icon. */
  icon?: string;
}

/** An image or GIF placed freely on the interface. */
export interface Decoration {
  id: string;
  /** Imported image inside Wallfy's folder. */
  path: string;
  /** Width in pixels before scaling. */
  width: number;
  /** Animated images: follow the song's tempo instead of their own speed. */
  sync: boolean;
  /** Beats for one loop of the animation when synced. */
  beats: number;
  /** Draw behind the interface instead of above it. */
  behind?: boolean;
}

export interface Design {
  elements: Record<string, ElementStyle>;
  decorations: Decoration[];
  /** Spanish source text → replacement shown in any language. */
  labels: Record<string, string>;
}

export function getDesign(): Design {
  const raw = (getState().config?.design ?? {}) as Partial<Design>;
  return {
    elements: raw.elements && typeof raw.elements === "object" ? raw.elements : {},
    labels: raw.labels && typeof raw.labels === "object" ? raw.labels : {},
    decorations: Array.isArray(raw.decorations) ? raw.decorations : [],
  };
}

const undoStack: Design[] = [];
const redoStack: Design[] = [];

function apply(design: Design) {
  setState((s) => (s.config ? { config: { ...s.config, design } } : {}));
  renderStyles(design);
  api.setDesign(design).then((config) => setState({ config })).catch((e) => notify(String(e), true));
}

/** Change the design; the previous version can be restored with Ctrl+Z. */
export function commitDesign(change: (design: Design) => Design) {
  const before = getDesign();
  const after = change(structuredClone(before));
  if (JSON.stringify(before) === JSON.stringify(after)) return;
  undoStack.push(before);
  if (undoStack.length > 200) undoStack.shift();
  redoStack.length = 0;
  apply(after);
}

export function updateElement(id: string, change: (style: ElementStyle) => ElementStyle | null) {
  commitDesign((design) => {
    const next = change({ ...design.elements[id] });
    if (!next || Object.values(next).every((v) => v === undefined || v === 0 || v === false)) delete design.elements[id];
    else design.elements[id] = next;
    return design;
  });
}

export function setLabel(source: string, value: string) {
  commitDesign((design) => {
    if (value.trim()) design.labels[source] = value;
    else delete design.labels[source];
    return design;
  });
}

export function undo() {
  const previous = undoStack.pop();
  if (!previous) return false;
  redoStack.push(getDesign());
  apply(previous);
  return true;
}

export function redo() {
  const next = redoStack.pop();
  if (!next) return false;
  undoStack.push(getDesign());
  apply(next);
  return true;
}

export const canUndo = () => undoStack.length > 0;
export const canRedo = () => redoStack.length > 0;

export function resetDesign() {
  commitDesign(() => ({ elements: {}, labels: {}, decorations: [] }));
}

const selector = (id: string) => `[data-wf-el="${CSS.escape(id)}"]`;

/** Write the design as CSS rules. Hidden elements stay visible (faded) while editing. */
export function renderStyles(design = getDesign()) {
  let element = document.getElementById("wf-design") as HTMLStyleElement | null;
  if (!element) {
    element = document.createElement("style");
    element.id = "wf-design";
    document.head.append(element);
  }
  const rules: string[] = [];
  for (const [id, style] of Object.entries(design.elements)) {
    const s = selector(id);
    const declarations: string[] = [];
    if (style.x || style.y) declarations.push(`translate: ${style.x ?? 0}px ${style.y ?? 0}px`);
    if (style.scale && style.scale !== 1) declarations.push(`scale: ${style.scale}`);
    if (declarations.length) rules.push(`${s} { ${declarations.join("; ")}; }`);
    if (style.hidden) rules.push(`body:not(.wf-editing) ${s} { display: none !important; }`, `body.wf-editing ${s} { opacity: 0.35; }`);
    if (style.icon) {
      const url = JSON.stringify(covers.file(style.icon));
      rules.push(
        `${s} .wf-icon { background: url(${url}) center / contain no-repeat; }`,
        `${s} .wf-icon > * { visibility: hidden; }`,
      );
    }
  }
  element.textContent = rules.join("\n");
}

export function setEditing(editing: boolean) {
  setState({ editing, selected: editing ? getState().selected : null });
  document.body.classList.toggle("wf-editing", editing);
}

export function addDecoration(path: string) {
  const id = `deco-${Date.now().toString(36)}`;
  commitDesign((design) => {
    design.decorations.push({ id, path, width: 180, sync: true, beats: 4 });
    return design;
  });
  return id;
}

export function updateDecoration(id: string, change: Partial<Decoration>) {
  commitDesign((design) => {
    design.decorations = design.decorations.map((d) => (d.id === id ? { ...d, ...change } : d));
    return design;
  });
}

export function removeDecoration(id: string) {
  commitDesign((design) => {
    design.decorations = design.decorations.filter((d) => d.id !== id);
    delete design.elements[`deco:${id}`];
    return design;
  });
}
