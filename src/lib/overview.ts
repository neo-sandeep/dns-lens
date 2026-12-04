import type { Bucket, OverviewRange } from "../types";

export const RANGE_LABELS: Record<OverviewRange, string> = {
  "24h": "Last 24 hours",
  "7d": "Last 7 days",
  "30d": "Last 30 days",
  all: "All stored history",
};

const SPAN_MS: Record<OverviewRange, number | null> = { "24h": 86_400_000, "7d": 7 * 86_400_000, "30d": 30 * 86_400_000, all: null };

/**
 * Returns one bucket per period from the range start (or the first stored bucket) to now,
 * with zero for periods that had no lookups, so quiet hours are visible instead of skipped.
 */
export function fillBuckets(stored: Bucket[], bucketMs: number, range: OverviewRange, now = Date.now()): Bucket[] {
  const span = SPAN_MS[range];
  const first = stored[0]?.start;
  if (first === undefined && span === null) return [];
  // Align the range start to the same grid as the stored buckets (they share the local offset).
  const grid = first ?? now - (now % bucketMs);
  const startRaw = span === null ? first! : now - span;
  const start = grid - Math.ceil((grid - startRaw) / bucketMs) * bucketMs;
  const counts = new Map(stored.map((b) => [b.start, b.lookups]));
  const out: Bucket[] = [];
  for (let t = start; t <= now; t += bucketMs) out.push({ start: t, lookups: counts.get(t) ?? 0 });
  return out;
}

export const percent = (part: number, whole: number) => (whole === 0 ? "—" : `${((100 * part) / whole).toFixed(1)} %`);
