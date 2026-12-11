// Spectrum visualizer on the real audio (FFT in the Rust core). The look and controls
// follow the idea of alonsocarballar/wave-visualizer (physics-based bars); the code is
// Wallfy's own.
import { useEffect, useRef } from "preact/hooks";
import { api } from "../api";
import { getPrefs } from "../prefs";
import { getState } from "../store";

function cssColor(name: string, fallback: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

export function Visualizer({ class: extra = "" }: { class?: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const element = canvas.current!;
    const context = element.getContext("2d")!;
    let heights: number[] = [], velocity: number[] = [];
    let frame = 0, busy = false, latest: number[] = [];
    const history: number[][] = [];
    const loop = () => {
      frame = requestAnimationFrame(loop);
      const prefs = getPrefs();
      const parent = element.parentElement;
      if (!parent) return;
      const ratio = devicePixelRatio || 1;
      const width = parent.clientWidth, height = parent.clientHeight;
      if (element.width !== Math.round(width * ratio) || element.height !== Math.round(height * ratio)) {
        element.width = Math.round(width * ratio);
        element.height = Math.round(height * ratio);
      }
      const count = Math.round(prefs.vizBars);
      if (heights.length !== count) {
        heights = new Array(count).fill(0);
        velocity = new Array(count).fill(0);
      }
      const { player } = getState();
      const playing = player.playing && !player.paused;
      // One request in flight at a time; the newest answer wins.
      if (playing && !busy) {
        busy = true;
        api.spectrum(count).then((bands) => { latest = bands; }).catch(() => {}).finally(() => { busy = false; });
      }
      // Delay (ms) compensates for output latency: replay older spectra.
      history.push(playing ? latest : []);
      const lag = Math.max(0, Math.round(prefs.vizDelayMs / 16.7));
      while (history.length > lag + 1) history.shift();
      const bands = history[0] ?? [];
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.clearRect(0, 0, width, height);
      const bottom = prefs.vizManualColors ? prefs.vizColorBottom : cssColor("--wf-button", "#b8a3f6");
      const top = prefs.vizManualColors ? prefs.vizColorTop : cssColor("--wf-text", "#ffffff");
      const gradient = context.createLinearGradient(0, height, 0, height * 0.15);
      gradient.addColorStop(0, bottom);
      gradient.addColorStop(1, top);
      context.fillStyle = gradient;
      context.globalAlpha = prefs.vizOpacity / 100;
      if (prefs.vizNeon) {
        context.shadowColor = bottom;
        context.shadowBlur = 14;
      } else context.shadowBlur = 0;
      const gap = Math.max(1, (width / count) * 0.22);
      const barWidth = width / count - gap;
      const maximum = height * (prefs.vizMirror ? 0.45 : 0.85) * prefs.vizSensitivity;
      for (let i = 0; i < count; i++) {
        // A spring towards the target height: tension pulls, friction damps.
        const target = Math.pow(bands[i] ?? 0, 1.6) * maximum;
        velocity[i] = (velocity[i] + (target - heights[i]) * prefs.vizTension) * prefs.vizFriction;
        heights[i] = Math.max(0, heights[i] + velocity[i]);
        const h = Math.max(2, Math.min(prefs.vizMirror ? height / 2 : height, heights[i]));
        const x = i * (barWidth + gap) + gap / 2;
        const radius = Math.min(barWidth / 2, 4);
        context.beginPath();
        if (prefs.vizMirror) context.roundRect(x, height / 2 - h, barWidth, h * 2, radius);
        else context.roundRect(x, height - h, barWidth, h, [radius, radius, 0, 0]);
        context.fill();
      }
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, []);
  return <canvas ref={canvas} class={`wf-visualizer ${extra}`} aria-hidden="true" />;
}
