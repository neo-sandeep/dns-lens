import { useState } from "react";
import type { Bucket } from "../../types";

const W = 720;
const H = 140;
const PAD_BOTTOM = 20;
const GAP = 2; // surface gap between adjacent bars

const HOUR = 3_600_000;

function bucketLabel(start: number, bucketMs: number): string {
  const d = new Date(start);
  if (bucketMs <= HOUR) {
    const end = new Date(start + bucketMs);
    const t = (x: Date) => x.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hour12: false });
    return `${d.toLocaleDateString(undefined, { month: "short", day: "numeric" })} ${t(d)}–${t(end)}`;
  }
  return d.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" });
}

/** Bar with a 4px rounded top and a square base on the baseline. */
function barPath(x: number, y: number, w: number, h: number): string {
  const r = Math.min(4, w / 2, h);
  return `M${x},${y + h}V${y + r}Q${x},${y} ${x + r},${y}H${x + w - r}Q${x + w},${y} ${x + w},${y + r}V${y + h}Z`;
}

/** Single-series activity bars (spec review 5.5): monochrome, accent only on the hovered bar, with a table view. */
export function ActivityChart({ buckets, bucketMs, caption }: { buckets: Bucket[]; bucketMs: number; caption: string }) {
  const [hover, setHover] = useState<number | null>(null);
  if (buckets.length === 0) return <p className="muted">No lookups in this range.</p>;

  const max = Math.max(1, ...buckets.map((b) => b.lookups));
  const plotH = H - PAD_BOTTOM;
  const slot = W / buckets.length;
  const barW = Math.max(1, slot - GAP);
  const peak = buckets.reduce((p, b) => (b.lookups > p.lookups ? b : p), buckets[0]);
  const ticks = [0, Math.floor((buckets.length - 1) / 2), buckets.length - 1];
  const shown = hover === null ? null : buckets[hover];

  return (
    <figure className="chart">
      <figcaption className="label">{caption}</figcaption>
      <p className="chart-readout" aria-live="polite">
        {shown
          ? `${bucketLabel(shown.start, bucketMs)} · ${shown.lookups.toLocaleString()} lookups`
          : `Peak ${bucketLabel(peak.start, bucketMs)} · ${peak.lookups.toLocaleString()} lookups`}
      </p>
      <svg viewBox={`0 0 ${W} ${H}`} className="chart-svg" role="img" aria-label={`${caption}. Peak ${peak.lookups} lookups.`}>
        <line x1={0} x2={W} y1={plotH} y2={plotH} className="chart-axis" />
        {buckets.map((b, i) => {
          const h = (b.lookups / max) * (plotH - 4);
          const x = i * slot + GAP / 2;
          return (
            <g key={b.start} onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(null)}>
              {/* Hit target spans the whole slot height, larger than the bar. */}
              <rect x={i * slot} y={0} width={slot} height={plotH} className="chart-hit" />
              {b.lookups > 0 && <path d={barPath(x, plotH - h, barW, h)} className={i === hover ? "chart-bar is-hover" : "chart-bar"} />}
            </g>
          );
        })}
        {ticks.map((i) => (
          <text key={i} x={Math.min(W - 2, Math.max(2, i * slot + slot / 2))} y={H - 4} className="chart-tick" textAnchor={i === 0 ? "start" : i === buckets.length - 1 ? "end" : "middle"}>
            {bucketLabel(buckets[i].start, bucketMs)}
          </text>
        ))}
      </svg>
      <details className="chart-table">
        <summary>Show as table</summary>
        <table className="events">
          <thead>
            <tr className="label">
              <th scope="col">Period</th>
              <th scope="col">Lookups</th>
            </tr>
          </thead>
          <tbody>
            {buckets.map((b) => (
              <tr key={b.start}>
                <td>{bucketLabel(b.start, bucketMs)}</td>
                <td className="mono">{b.lookups.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
