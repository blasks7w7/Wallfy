import { useEffect, useRef, useState } from "preact/hooks";
import { api, type Equalizer, type Mix } from "../api";
import { t, useLanguage } from "../i18n";
import { updateConfig } from "../library";
import { setPrefs, usePrefs } from "../prefs";
import { setState, useStore } from "../store";
import { Icon } from "./Icon";


export const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const MAX_DB = 12;
const FLAT = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/** Built-in curves (dB per band, 31 Hz → 16 kHz). */
export const PRESETS: { id: string; es: string; en: string; bands: number[] }[] = [
  { id: "flat", es: "Plano", en: "Flat", bands: FLAT },
  { id: "bass", es: "Más graves", en: "Bass boost", bands: [6, 5, 4, 2.5, 1, 0, 0, 0, 0, 0] },
  { id: "bass-cut", es: "Menos graves", en: "Bass reducer", bands: [-6, -5, -4, -2.5, -1, 0, 0, 0, 0, 0] },
  { id: "treble", es: "Más agudos", en: "Treble boost", bands: [0, 0, 0, 0, 0, 0.5, 2, 3.5, 5, 6] },
  { id: "vocal", es: "Voces", en: "Vocal", bands: [-2, -2, -1, 1, 3, 3.5, 3, 1.5, 0, -1] },
  { id: "pop", es: "Pop", en: "Pop", bands: [-1, 0, 2, 3.5, 4, 3, 1, 0, -0.5, -1] },
  { id: "rock", es: "Rock", en: "Rock", bands: [4.5, 3.5, 2, 0.5, -1, -0.5, 1.5, 3, 4, 4.5] },
  { id: "electronic", es: "Electrónica", en: "Electronic", bands: [4.5, 4, 1.5, 0, -1.5, 1.5, 0.5, 1.5, 4, 5] },
  { id: "hiphop", es: "Hip-hop", en: "Hip-hop", bands: [5, 4.5, 1.5, 3, -1, -1, 1.5, -0.5, 2, 3] },
  { id: "jazz", es: "Jazz", en: "Jazz", bands: [3.5, 2.5, 1, 2, -1.5, -1.5, 0, 1.5, 3, 3.5] },
  { id: "classical", es: "Clásica", en: "Classical", bands: [4, 3, 2.5, 2, -1, -1, 0, 2, 3, 3.5] },
  { id: "acoustic", es: "Acústica", en: "Acoustic", bands: [4, 3.5, 3, 1, 2, 1.5, 3, 3.5, 3, 2] },
  { id: "loudness", es: "Sonoridad", en: "Loudness", bands: [5, 4, 2, 0, -1, -1, 0, 1, 3, 4] },
  { id: "night", es: "Noche (volumen bajo)", en: "Late night", bands: [3, 2.5, 1.5, 0.5, 0, 0, 0.5, 1.5, 2, 1.5] },
  { id: "small", es: "Altavoces pequeños", en: "Small speakers", bands: [-4, -2, 3.5, 3, 1.5, 0.5, 0, -0.5, -1, -1.5] },
];

const sameCurve = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 0.05);

/** Magnitude response in dB of the same filters the core uses (RBJ biquads). */
function response(bands: number[], preamp: number, frequency: number, rate = 48000) {
  let total = preamp;
  bands.forEach((gain, index) => {
    if (gain === 0) return;
    const f0 = BANDS[index];
    const a = 10 ** (gain / 40);
    const w0 = (2 * Math.PI * f0) / rate;
    const sin = Math.sin(w0), cos = Math.cos(w0);
    let b0, b1, b2, a0, a1, a2;
    if (index === 0 || index === 9) {
      const root = 2 * Math.sqrt(a) * (sin / 2) * Math.SQRT2;
      const s = index === 0 ? 1 : -1;
      b0 = a * ((a + 1) - s * (a - 1) * cos + root);
      b1 = s * 2 * a * ((a - 1) - s * (a + 1) * cos);
      b2 = a * ((a + 1) - s * (a - 1) * cos - root);
      a0 = (a + 1) + s * (a - 1) * cos + root;
      a1 = -s * 2 * ((a - 1) + s * (a + 1) * cos);
      a2 = (a + 1) + s * (a - 1) * cos - root;
    } else {
      const alpha = sin / (2 * Math.SQRT2);
      [b0, b1, b2, a0, a1, a2] = [1 + alpha * a, -2 * cos, 1 - alpha * a, 1 + alpha / a, -2 * cos, 1 - alpha / a];
    }
    const w = (2 * Math.PI * frequency) / rate;
    const re = (c0: number, c1: number, c2: number) => c0 + c1 * Math.cos(w) + c2 * Math.cos(2 * w);
    const im = (c1: number, c2: number) => -(c1 * Math.sin(w) + c2 * Math.sin(2 * w));
    const num = Math.hypot(re(b0, b1, b2), im(b1, b2));
    const den = Math.hypot(re(a0, a1, a2), im(a1, a2));
    total += 20 * Math.log10(num / den);
  });
  return total;
}

function Curve({ bands, preamp, enabled }: { bands: number[]; preamp: number; enabled: boolean }) {
  const width = 300, height = 90, range = 15;
  const points: string[] = [];
  for (let i = 0; i <= 120; i++) {
    const frequency = 20 * 1000 ** (i / 120); // 20 Hz → 20 kHz, log scale
    const db = enabled ? Math.max(-range, Math.min(range, response(bands, preamp, frequency))) : 0;
    points.push(`${((i / 120) * width).toFixed(1)},${(height / 2 - (db / range) * (height / 2)).toFixed(1)}`);
  }
  const line = points.join(" ");
  return (
    <svg class="wf-eq-curve" viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" aria-hidden="true">
      <line x1="0" x2={width} y1={height / 2} y2={height / 2} class="wf-eq-zero" />
      <polygon points={`0,${height / 2} ${line} ${width},${height / 2}`} class="wf-eq-area" />
      <polyline points={line} class="wf-eq-line" />
    </svg>
  );
}

const label = (hz: number) => (hz >= 1000 ? `${hz / 1000}k` : `${hz}`);

function Band({ value, hz, disabled, onInput }: { value: number; hz: number; disabled: boolean; onInput: (v: number) => void }) {
  return (
    <label class="wf-eq-band" title={`${label(hz)} Hz · ${value > 0 ? "+" : ""}${value.toFixed(1)} dB`}>
      <span class="wf-eq-value">{value > 0 ? "+" : ""}{Math.round(value)}</span>
      <input type="range" class="wf-eq-slider" min={-MAX_DB} max={MAX_DB} step={0.5} value={value} disabled={disabled}
        aria-label={`${label(hz)} Hz`} onInput={(e) => onInput(Number((e.target as HTMLInputElement).value))}
        onDblClick={() => onInput(0)} />
      <span class="wf-eq-hz">{label(hz)}</span>
    </label>
  );
}

/** Sends at most one update per animation frame while dragging. */
function useSender<T>(send: (value: T) => void) {
  const pending = useRef<T | null>(null);
  const frame = useRef(0);
  useEffect(() => () => cancelAnimationFrame(frame.current), []);
  return (value: T) => {
    pending.current = value;
    if (frame.current) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = 0;
      if (pending.current !== null) send(pending.current);
    });
  };
}

export function EqualizerControls() {
  useLanguage();
  const saved = useStore((s) => s.config?.equalizer);
  const prefs = usePrefs();
  const [draft, setDraft] = useState<Equalizer | null>(null);
  const eq: Equalizer = draft ?? saved ?? { enabled: false, preamp: 0, bands: FLAT };
  const [naming, setNaming] = useState<string | null>(null);
  const send = useSender((value: Equalizer) => updateConfig(api.setAudio(value, null)));

  useEffect(() => {
    // Drop the local copy once the core confirms it.
    if (draft && saved && sameCurve(draft.bands, saved.bands) && draft.preamp === saved.preamp && draft.enabled === saved.enabled) setDraft(null);
  }, [saved]);

  const change = (next: Partial<Equalizer>) => {
    const value = { ...eq, ...next };
    setDraft(value);
    send(value);
  };
  const custom = prefs.eqPresets;
  const active = PRESETS.find((p) => sameCurve(p.bands, eq.bands))?.id
    ?? Object.keys(custom).find((name) => sameCurve(custom[name], eq.bands)) ?? null;
  const peak = Math.max(0, ...eq.bands);

  return (
    <div class={`wf-eq${eq.enabled ? "" : " wf-eq-off"}`}>
      <div class="wf-eq-top">
        <label class="wf-toggle-row wf-eq-switch">
          <span>{t("Ecualizador", "Equalizer")}</span>
          <input type="checkbox" class="wf-toggle" checked={eq.enabled} onChange={(e) => change({ enabled: (e.target as HTMLInputElement).checked })} />
        </label>
      </div>
      <Curve bands={eq.bands} preamp={eq.preamp} enabled={eq.enabled} />
      <div class="wf-eq-bands">
        {BANDS.map((hz, i) => (
          <Band key={hz} hz={hz} value={eq.bands[i]} disabled={!eq.enabled}
            onInput={(v) => change({ bands: eq.bands.map((b, j) => (j === i ? v : b)) })} />
        ))}
      </div>
      <label class="wf-field wf-range wf-eq-preamp">
        <span>{t("Preamplificador", "Preamp")} · {eq.preamp > 0 ? "+" : ""}{eq.preamp.toFixed(1)} dB</span>
        <input type="range" min={-MAX_DB} max={MAX_DB} step={0.5} value={eq.preamp} disabled={!eq.enabled}
          onInput={(e) => change({ preamp: Number((e.target as HTMLInputElement).value) })} onDblClick={() => change({ preamp: 0 })} />
      </label>
      {eq.enabled && peak + eq.preamp > 3 && (
        <p class="wf-muted wf-small-text">
          {t("Las bandas suben mucho: baja el preamplificador para evitar distorsión.", "Bands are boosted a lot: lower the preamp to avoid distortion.")}{" "}
          <button class="wf-link" onClick={() => change({ preamp: -peak })}>{t("Ajustar", "Adjust")} ({-peak} dB)</button>
        </p>
      )}
      <div class="wf-eq-presets">
        {PRESETS.map((preset) => (
          <button key={preset.id} class={`wf-chip${active === preset.id ? " wf-active" : ""}`}
            onClick={() => change({ bands: [...preset.bands], enabled: true })}>{t(preset.es, preset.en)}</button>
        ))}
        {Object.keys(custom).map((name) => (
          <span key={name} class={`wf-chip wf-eq-custom${active === name ? " wf-active" : ""}`}>
            <button onClick={() => change({ bands: [...custom[name]], enabled: true })}>{name}</button>
            <button class="wf-eq-remove" title={t("Eliminar preset", "Delete preset")}
              onClick={() => { const next = { ...custom }; delete next[name]; setPrefs({ eqPresets: next }); }}>
              <Icon name="close" size={12} />
            </button>
          </span>
        ))}
      </div>
      {naming === null ? (
        <div class="wf-row">
          <button class="wf-button wf-small" disabled={!!active} onClick={() => setNaming("")}>
            <Icon name="plus" size={14} /> {t("Guardar como preset", "Save as preset")}
          </button>
          <button class="wf-button wf-small" onClick={() => change({ bands: [...FLAT], preamp: 0 })}>{t("Restablecer", "Reset")}</button>
        </div>
      ) : (
        <form class="wf-row" onSubmit={(e) => {
          e.preventDefault();
          const name = naming.trim();
          if (name) setPrefs({ eqPresets: { ...custom, [name]: [...eq.bands] } });
          setNaming(null);
        }}>
          <input class="wf-input wf-grow" autoFocus placeholder={t("Nombre del preset", "Preset name")} maxLength={32}
            value={naming} onInput={(e) => setNaming((e.target as HTMLInputElement).value)}
            onKeyDown={(e) => e.key === "Escape" && setNaming(null)} />
          <button class="wf-button wf-small" type="submit">{t("Guardar", "Save")}</button>
        </form>
      )}
    </div>
  );
}

export function MixControls() {
  useLanguage();
  const saved = useStore((s) => s.config?.mix);
  const [draft, setDraft] = useState<Mix | null>(null);
  const mix: Mix = draft ?? saved ?? { crossfade: 0, on_skip: false, keep_albums: true, beat_sync: false };
  const send = useSender((value: Mix) => updateConfig(api.setAudio(null, value)));
  useEffect(() => {
    if (draft && saved && JSON.stringify(draft) === JSON.stringify(saved)) setDraft(null);
  }, [saved]);
  const change = (next: Partial<Mix>) => {
    const value = { ...mix, ...next };
    setDraft(value);
    send(value);
  };
  const on = mix.crossfade > 0;
  const row = (name: keyof Mix, text: string, help?: string) => (
    <label class="wf-toggle-row">
      <span><span>{text}</span>{help && <small class="wf-muted">{help}</small>}</span>
      <input type="checkbox" class="wf-toggle" checked={!!mix[name]} disabled={!on}
        onChange={(e) => change({ [name]: (e.target as HTMLInputElement).checked } as Partial<Mix>)} />
    </label>
  );
  return (
    <div class={`wf-mix${on ? "" : " wf-mix-off"}`}>
      <label class="wf-field wf-range">
        <span>{t("Fundido entre canciones", "Crossfade")} · {on ? `${mix.crossfade} s` : t("desactivado (sin pausas)", "off (gapless)")}</span>
        <input type="range" min={0} max={12} step={1} value={mix.crossfade}
          onInput={(e) => change({ crossfade: Number((e.target as HTMLInputElement).value) })} />
      </label>
      {row("on_skip", t("Mezclar también al saltar o elegir otra canción", "Also mix when skipping or picking a song"),
        t("Fundido corto, de hasta 3 segundos.", "A short fade, up to 3 seconds."))}
      {row("keep_albums", t("No mezclar canciones seguidas del mismo álbum", "Don't mix consecutive tracks of an album"),
        t("Los discos continuos siguen sonando sin cortes.", "Continuous albums keep playing seamlessly."))}
      {row("beat_sync", t("Mezclar al ritmo", "Beat-matched mix"),
        t("Ajusta el fundido a compases completos usando el BPM y empieza la siguiente canción en su primer pulso. El tempo se analiza en tu equipo.",
          "Fits the fade to whole bars using the BPM and starts the next song on its first beat. Tempo is analyzed on your computer."))}
    </div>
  );
}

/** Right-hand panel opened from the player bar. */
export function AudioPanel() {
  useLanguage();
  return (
    <aside class="wf-panel wf-audio-panel Root__right-sidebar" data-wf-el="audio" aria-label={t("Audio", "Audio")}>
      <div class="wf-panel-head">
        <h2>{t("Ecualizador y mezcla", "Equalizer and mixing")}</h2>
        <button class="wf-icon-button" title={t("Cerrar", "Close")} onClick={() => setState({ panel: null })}>
          <Icon name="close" size={18} />
        </button>
      </div>
      <div class="wf-panel-body">
        <EqualizerControls />
        <h3>{t("Mezcla de pistas", "Track mixing")}</h3>
        <MixControls />
      </div>
    </aside>
  );
}
