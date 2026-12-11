import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { api, covers, type TrackDetails } from "../api";
import { t, useLanguage } from "../i18n";
import { updateConfig } from "../library";
import { notify, setState, useStore, type MenuItem } from "../store";
import { Cover } from "./Cover";
import { Icon } from "./Icon";

/** Custom title and cover for a track, album, artist or playlist. Files are not modified. */
function DetailsDialog() {
  useLanguage();
  const details = useStore((s) => s.details);
  const [title, setTitle] = useState("");
  /** undefined: unchanged · "": back to the original · path: new image. */
  const [cover, setCover] = useState<string | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const [fields, setFields] = useState({ artists: "", album: "", album_artist: "", year: "", number: "" });
  const [reset, setReset] = useState(false);
  useEffect(() => {
    setTitle(details?.title ?? "");
    setCover(undefined);
    setBusy(false);
    setReset(false);
    const track = details?.track;
    setFields({
      artists: track?.artists.join("; ") ?? "",
      album: track?.album ?? "",
      album_artist: track?.album_artist ?? "",
      year: track?.year ?? "",
      number: track?.number ? String(track.number) : "",
    });
  }, [details]);
  if (!details) return null;
  const close = () => setState({ details: null });
  const preview = cover === undefined ? details.cover : cover === "" ? null : covers.file(cover);
  const choose = async () => {
    const file = await open({
      title: t("Elegir imagen", "Choose image"),
      filters: [{ name: t("Imágenes", "Images"), extensions: ["jpg", "jpeg", "png", "webp", "gif"] }],
    });
    if (typeof file !== "string") return;
    try {
      setCover(await api.importImage(file));
    } catch (error) {
      notify(String(error), true);
    }
  };
  const save = async (event: Event) => {
    event.preventDefault();
    setBusy(true);
    const newTitle = title.trim() === details.title ? undefined : title.trim() === details.original ? "" : title.trim();
    const track = details.track;
    let songDetails: TrackDetails | undefined;
    if (track && reset) songDetails = { reset: true };
    else if (track) {
      const artists = fields.artists.split(/[;\n]/).map((a) => a.trim()).filter(Boolean);
      songDetails = {
        artists: artists.join("; ") !== track.artists.join("; ") ? artists : undefined,
        album: fields.album.trim() !== track.album ? fields.album.trim() : undefined,
        album_artist: fields.album_artist.trim() !== track.album_artist ? fields.album_artist.trim() : undefined,
        year: fields.year.trim() !== track.year ? fields.year.trim() : undefined,
        number: (Number(fields.number) || 0) !== track.number ? Number(fields.number) || 0 : undefined,
      };
    }
    await updateConfig(api.setOverride(details.key, reset ? undefined : newTitle, cover, songDetails));
    close();
  };
  return (
    <div class="wf-modal-backdrop" onClick={close}>
      <form class="wf-modal wf-details" onClick={(e) => e.stopPropagation()} onSubmit={save}
        onKeyDown={(e) => e.key === "Escape" && close()}>
        <h2>{t("Editar detalles", "Edit details")} · <span class="wf-muted">{details.kind}</span></h2>
        <div class="wf-details-body">
          <button type="button" class="wf-details-cover" onClick={choose} title={t("Elegir imagen", "Choose image")}>
            <Cover src={preview} seed={details.original} round={details.round} icon="image" size={480} />
            <span class="wf-page-cover-edit"><Icon name="image" size={28} /></span>
          </button>
          <div class="wf-details-fields">
            <label class="wf-field">
              <span>{t("Título", "Title")}</span>
              <input class="wf-input" value={title} maxLength={200} onInput={(e) => setTitle((e.target as HTMLInputElement).value)} />
            </label>
            {details.track && (
              <>
                <label class="wf-field">
                  <span>{t("Artistas (separados con ;)", "Artists (separated by ;)")}</span>
                  <input class="wf-input" value={fields.artists} disabled={reset} onInput={(e) => setFields({ ...fields, artists: (e.target as HTMLInputElement).value })} />
                </label>
                <label class="wf-field">
                  <span>{t("Álbum", "Album")}</span>
                  <input class="wf-input" value={fields.album} disabled={reset} onInput={(e) => setFields({ ...fields, album: (e.target as HTMLInputElement).value })} />
                </label>
                <label class="wf-field">
                  <span>{t("Artista del álbum", "Album artist")}</span>
                  <input class="wf-input" value={fields.album_artist} disabled={reset} onInput={(e) => setFields({ ...fields, album_artist: (e.target as HTMLInputElement).value })} />
                </label>
                <div class="wf-row">
                  <label class="wf-field wf-grow">
                    <span>{t("Año", "Year")}</span>
                    <input class="wf-input" value={fields.year} maxLength={10} disabled={reset} onInput={(e) => setFields({ ...fields, year: (e.target as HTMLInputElement).value })} />
                  </label>
                  <label class="wf-field wf-grow">
                    <span>{t("Nº de pista", "Track no.")}</span>
                    <input class="wf-input" type="number" min="0" max="999" value={fields.number} disabled={reset} onInput={(e) => setFields({ ...fields, number: (e.target as HTMLInputElement).value })} />
                  </label>
                </div>
                {details.track.edited && (
                  <label class="wf-toggle-row">
                    <span>{t("Restaurar los datos originales del archivo", "Restore the file's original details")}</span>
                    <input type="checkbox" class="wf-toggle" checked={reset} onChange={() => setReset(!reset)} />
                  </label>
                )}
              </>
            )}
            {title.trim() !== details.original && !reset && (
              <button type="button" class="wf-button wf-small" onClick={() => setTitle(details.original)}>
                {t("Usar el título original", "Use the original title")}
              </button>
            )}
            <div class="wf-row">
              <button type="button" class="wf-button wf-small" onClick={choose}>{t("Elegir imagen…", "Choose image…")}</button>
              {(details.hasCustomCover || cover) && cover !== "" && (
                <button type="button" class="wf-button wf-small" onClick={() => setCover("")}>{t("Portada original", "Original cover")}</button>
              )}
            </div>
            <p class="wf-muted wf-small-text">{t("Los cambios se guardan en Wallfy. Tus archivos de música no se modifican.",
              "Changes are saved in Wallfy. Your music files are not modified.")}</p>
          </div>
        </div>
        <div class="wf-modal-actions">
          <button type="button" class="wf-button" onClick={close}>{t("Cancelar", "Cancel")}</button>
          <button type="submit" class="wf-button wf-primary" disabled={busy || !title.trim()}>{t("Guardar", "Save")}</button>
        </div>
      </form>
    </div>
  );
}

function Menu({ items, x, y, nested = false }: { items: MenuItem[]; x: number; y: number; nested?: boolean }) {
  const ref = useRef<HTMLUListElement>(null);
  const [position, setPosition] = useState({ x, y });
  const [open, setOpen] = useState<number | null>(null);
  useLayoutEffect(() => {
    // Keep the menu inside the window.
    const rect = ref.current!.getBoundingClientRect();
    setPosition({
      x: x + rect.width > innerWidth - 8 ? Math.max(8, (nested ? x - rect.width - 200 : innerWidth - rect.width - 8)) : x,
      y: y + rect.height > innerHeight - 8 ? Math.max(8, innerHeight - rect.height - 8) : y,
    });
  }, [x, y]);
  return (
    <ul ref={ref} class="wf-menu main-contextMenu-menu" role="menu" style={{ left: `${position.x}px`, top: `${position.y}px` }}
      onClick={(e) => e.stopPropagation()} onContextMenu={(e) => e.preventDefault()}>
      {items.map((item, index) => item.separator ? <li key={index} class="wf-menu-separator" role="separator" /> : (
        <li key={index} role="menuitem" class={`wf-menu-item main-contextMenu-menuItem main-contextMenu-menuItemButton${item.danger ? " wf-danger" : ""}${item.items ? " wf-has-submenu" : ""}`}
          onMouseEnter={() => setOpen(item.items ? index : null)}
          onClick={() => {
            if (item.items) return setOpen(index);
            setState({ menu: null });
            item.action?.();
          }}>
          <span>{item.label}</span>
          {item.items && <Icon name="chevron" size={16} />}
          {item.items && open === index && <SubMenu items={item.items} />}
        </li>
      ))}
    </ul>
  );
}

function SubMenu({ items }: { items: MenuItem[] }) {
  const anchor = useRef<HTMLSpanElement>(null);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  useLayoutEffect(() => {
    const rect = anchor.current!.parentElement!.getBoundingClientRect();
    setAt({ x: rect.right - 4, y: rect.top - 6 });
  }, []);
  return <span ref={anchor}>{at && <Menu items={items} x={at.x} y={at.y} nested />}</span>;
}

function Prompt() {
  useLanguage();
  const prompt = useStore((s) => s.prompt);
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    setValue(prompt?.value ?? "");
    setBusy(false);
    setTimeout(() => input.current?.select(), 0);
  }, [prompt]);
  if (!prompt) return null;
  const close = () => setState({ prompt: null });
  const submit = async (event: Event) => {
    event.preventDefault();
    if (prompt.input && !value.trim()) return;
    setBusy(true);
    try {
      await prompt.submit(value.trim());
      close();
    } finally {
      setBusy(false);
    }
  };
  return (
    <div class="wf-modal-backdrop" onClick={close}>
      <form class="wf-modal" onClick={(e) => e.stopPropagation()} onSubmit={submit}
        onKeyDown={(e) => e.key === "Escape" && close()}>
        <h2>{prompt.title}</h2>
        {prompt.message && <p>{prompt.message}</p>}
        {prompt.input && (
          <input ref={input} class="wf-input" value={value} maxLength={120}
            onInput={(e) => setValue((e.target as HTMLInputElement).value)} />
        )}
        <div class="wf-modal-actions">
          <button type="button" class="wf-button" onClick={close}>{t("Cancelar", "Cancel")}</button>
          <button type="submit" class={`wf-button wf-primary${prompt.danger ? " wf-danger" : ""}`}
            disabled={busy || (prompt.input && !value.trim())} autoFocus={!prompt.input}>
            {prompt.confirm}
          </button>
        </div>
      </form>
    </div>
  );
}

export function Overlays() {
  useLanguage();
  const menu = useStore((s) => s.menu);
  const toast = useStore((s) => s.toast);
  const dropping = useStore((s) => s.dropping);
  useEffect(() => {
    if (!menu) return;
    const close = () => setState({ menu: null });
    const key = (e: KeyboardEvent) => e.key === "Escape" && close();
    addEventListener("click", close);
    addEventListener("blur", close);
    addEventListener("keydown", key);
    addEventListener("resize", close);
    return () => {
      removeEventListener("click", close);
      removeEventListener("blur", close);
      removeEventListener("keydown", key);
      removeEventListener("resize", close);
    };
  }, [menu]);
  return (
    <>
      {menu && (
        <div class="wf-menu-layer" onContextMenu={(e) => { e.preventDefault(); setState({ menu: null }); }}>
          <Menu key={`${menu.x},${menu.y}`} items={menu.items} x={menu.x} y={menu.y} />
        </div>
      )}
      <Prompt />
      <DetailsDialog />
      {toast && <div key={toast.id} class={`wf-toast${toast.error ? " wf-error" : ""}`} role="status">{toast.text}</div>}
      {dropping && (
        <div class="wf-drop">
          <Icon name="music" size={48} />
          <span>{t("Suelta la música aquí", "Drop your music here")}</span>
        </div>
      )}
    </>
  );
}
