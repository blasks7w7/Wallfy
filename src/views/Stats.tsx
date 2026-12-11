import { useEffect, useState } from "preact/hooks";
import { invoke } from "@tauri-apps/api/core";
import type { Track } from "../api";
import { Cover } from "../components/Cover";
import { t, useLanguage } from "../i18n";
import { albumArtist, albumCover, albumLabel, artistCover, artistLabel, artistsOf, caption, openMenu, playFrom, trackCover, trackMenu, trackTitle } from "../library";
import { getState, navigate, useStore } from "../store";

interface StatsData {
  tracks: Record<string, { seconds: number; plays: number; last: number }>;
  hours: Record<string, number>;
  history: { id: string; at: number; seconds: number }[];
}

const DAY = 86_400_000;

function duration(seconds: number) {
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return `${hours.toLocaleString()} h ${minutes % 60} min`;
}

function startOfDay(ms: number) {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

function ago(at: number) {
  const seconds = Date.now() / 1000 - at;
  const english = getState().config?.language !== "es";
  const format = new Intl.RelativeTimeFormat(english ? "en" : "es", { numeric: "auto" });
  if (seconds < 3600) return format.format(-Math.max(1, Math.round(seconds / 60)), "minute");
  if (seconds < 86_400) return format.format(-Math.round(seconds / 3600), "hour");
  return format.format(-Math.round(seconds / 86_400), "day");
}

function Tile({ label, seconds }: { label: string; seconds: number }) {
  return (
    <div class="wf-stat-tile">
      <span class="wf-stat-label">{label}</span>
      <strong class="wf-stat-value">{duration(seconds)}</strong>
    </div>
  );
}

/** Minutes listened per day for the last 30 days. One series: one hue, no legend. */
function DailyChart({ days }: { days: { day: number; seconds: number }[] }) {
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(60, ...days.map((d) => d.seconds));
  const language = getState().config?.language === "es" ? "es" : "en";
  const label = (day: number) => new Date(day).toLocaleDateString(language, { day: "numeric", month: "short" });
  const total = days.reduce((sum, d) => sum + d.seconds, 0);
  return (
    <figure class="wf-chart" aria-label={t("Minutos escuchados por día, últimos 30 días", "Minutes listened per day, last 30 days")}>
      <figcaption>
        <h2>{t("Tiempo escuchado por día", "Time listened per day")}</h2>
        <span class="wf-muted">{t("Últimos 30 días", "Last 30 days")} · {duration(total)}</span>
      </figcaption>
      <div class="wf-chart-plot" onPointerLeave={() => setHover(null)}>
        <div class="wf-chart-grid"><span>{Math.round(max / 60)} min</span><span>{Math.round(max / 120)} min</span><span>0</span></div>
        <div class="wf-chart-bars">
          {days.map((d, i) => (
            <div key={d.day} class={`wf-chart-slot${hover === i ? " wf-active" : ""}`} onPointerEnter={() => setHover(i)}>
              <div class="wf-chart-bar" style={{ height: `${(d.seconds / max) * 100}%` }} />
            </div>
          ))}
        </div>
        {hover !== null && (
          <div class="wf-chart-tip" style={{ left: `${((hover + 0.5) / days.length) * 100}%` }}>
            <strong>{label(days[hover].day)}</strong>
            <span>{duration(days[hover].seconds)}</span>
          </div>
        )}
      </div>
      <div class="wf-chart-axis">
        {[0, 7, 14, 21, 29].map((i) => <span key={i} style={{ left: `${((i + 0.5) / days.length) * 100}%` }}>{label(days[i].day)}</span>)}
      </div>
    </figure>
  );
}

function Ranked({ title, rows }: { title: string; rows: { key: string; cover: string | null; seed: string; round?: boolean; name: string; sub: string; value: string; open: () => void; menu?: (e: MouseEvent) => void }[] }) {
  if (!rows.length) return null;
  return (
    <section class="wf-stat-list">
      <h2>{title}</h2>
      <ol>
        {rows.map((row, i) => (
          <li key={row.key} onClick={row.open} onContextMenu={row.menu}>
            <span class="wf-stat-rank">{i + 1}</span>
            <Cover src={row.cover} seed={row.seed} round={row.round} size={80} />
            <div class="wf-queue-text"><span>{row.name}</span><small>{row.sub}</small></div>
            <span class="wf-stat-number">{row.value}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export function StatsView() {
  useLanguage();
  const byId = useStore((s) => s.byId);
  const playing = useStore((s) => s.player.current);
  const [data, setData] = useState<StatsData | null>(null);
  useEffect(() => {
    const load = () => invoke<StatsData>("stats").then(setData).catch(() => {});
    load();
    const timer = setInterval(load, 15_000);
    return () => clearInterval(timer);
  }, [playing]);
  if (!data) return <div class="wf-empty">{t("Cargando…", "Loading…")}</div>;

  const now = Date.now();
  const today = startOfDay(now);
  const since = (ms: number) => Object.entries(data.hours).reduce((sum, [hour, s]) => (Number(hour) * 3_600_000 >= ms ? sum + s : sum), 0);
  const total = Object.values(data.hours).reduce((a, b) => a + b, 0);
  const days = Array.from({ length: 30 }, (_, i) => ({ day: today - (29 - i) * DAY, seconds: 0 }));
  for (const [hour, seconds] of Object.entries(data.hours)) {
    const day = startOfDay(Number(hour) * 3_600_000);
    const slot = days.find((d) => d.day === day);
    if (slot) slot.seconds += seconds;
  }

  const known = Object.entries(data.tracks)
    .map(([id, stat]) => ({ track: byId.get(id), stat }))
    .filter((e): e is { track: Track; stat: StatsData["tracks"][string] } => !!e.track);
  const topTracks = [...known].sort((a, b) => b.stat.seconds - a.stat.seconds).slice(0, 15);
  const artists = new Map<string, { seconds: number; plays: number }>();
  const albums = new Map<string, { album: string; artist: string; seconds: number; plays: number }>();
  for (const { track, stat } of known) {
    for (const name of artistsOf(track)) {
      const a = artists.get(name) ?? { seconds: 0, plays: 0 };
      a.seconds += stat.seconds; a.plays += stat.plays;
      artists.set(name, a);
    }
    const key = `${track.album}\u0000${albumArtist(track)}`;
    const al = albums.get(key) ?? { album: track.album, artist: albumArtist(track), seconds: 0, plays: 0 };
    al.seconds += stat.seconds; al.plays += stat.plays;
    albums.set(key, al);
  }
  const plays = (n: number) => `${n.toLocaleString()} ${n === 1 ? t("reproducción", "play") : t("reproducciones", "plays")}`;
  const topList = topTracks.map((e) => e.track);

  return (
    <div class="wf-scroll">
      <div class="wf-stats">
        <h1 class="wf-view-title" data-wf-el="stats.title">{t("Estadísticas", "Stats")}</h1>
        <div class="wf-stat-tiles" data-wf-el="stats.tiles">
          <Tile label={t("Hoy", "Today")} seconds={since(today)} />
          <Tile label={t("Últimos 7 días", "Last 7 days")} seconds={since(today - 6 * DAY)} />
          <Tile label={t("Últimos 30 días", "Last 30 days")} seconds={since(today - 29 * DAY)} />
          <Tile label={t("En total", "All time")} seconds={total} />
        </div>
        {total === 0 ? (
          <p class="wf-empty">{t("Escucha música y aquí aparecerá cuánto tiempo y qué has escuchado.", "Listen to music and your listening time and favorites will show up here.")}</p>
        ) : (
          <>
            <DailyChart days={days} />
            <div class="wf-stat-columns">
              <Ranked title={t("Canciones más escuchadas", "Top songs")} rows={topTracks.map(({ track, stat }) => ({
                key: track.id, cover: trackCover(track, 80), seed: track.album, name: trackTitle(track),
                sub: `${caption(track)} · ${plays(stat.plays)}`, value: duration(stat.seconds),
                open: () => playFrom(topList, track.id), menu: (e: MouseEvent) => openMenu(e, trackMenu(track, topList)),
              }))} />
              <Ranked title={t("Artistas más escuchados", "Top artists")} rows={[...artists.entries()].sort((a, b) => b[1].seconds - a[1].seconds).slice(0, 10).map(([name, a]) => ({
                key: name, cover: artistCover(name, 80), seed: name, round: true, name: artistLabel(name),
                sub: plays(a.plays), value: duration(a.seconds), open: () => navigate({ view: "artist", name }),
              }))} />
              <Ranked title={t("Álbumes más escuchados", "Top albums")} rows={[...albums.values()].sort((a, b) => b.seconds - a.seconds).slice(0, 10).map((a) => ({
                key: `${a.album}${a.artist}`, cover: albumCover(a.album, a.artist, 80), seed: a.album, name: albumLabel(a.album, a.artist),
                sub: `${artistLabel(a.artist)} · ${plays(a.plays)}`, value: duration(a.seconds),
                open: () => navigate({ view: "album", album: a.album, artist: a.artist }),
              }))} />
            </div>
            <section class="wf-stat-list" data-wf-el="stats.history">
              <h2>{t("Historial", "History")}</h2>
              <ol class="wf-history">
                {[...data.history].reverse().slice(0, 150).map((play) => {
                  const track = byId.get(play.id);
                  if (!track) return null;
                  return (
                    <li key={`${play.at}${play.id}`} onClick={() => playFrom([track], track.id)} onContextMenu={(e) => openMenu(e, trackMenu(track, [track]))}>
                      <Cover src={trackCover(track, 80)} seed={track.album} size={80} />
                      <div class="wf-queue-text"><span>{trackTitle(track)}</span><small>{caption(track)}</small></div>
                      <span class="wf-stat-number wf-muted">{ago(play.at)}</span>
                    </li>
                  );
                })}
              </ol>
            </section>
          </>
        )}
      </div>
    </div>
  );
}
