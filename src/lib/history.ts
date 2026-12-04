import type { HistoryFilter } from "../types";

export const RANGES = {
  all: { label: "All time", ms: null },
  "1h": { label: "Last hour", ms: 3_600_000 },
  "24h": { label: "Last 24 hours", ms: 86_400_000 },
  "7d": { label: "Last 7 days", ms: 7 * 86_400_000 },
} as const;
export type Range = keyof typeof RANGES;

/** What the filter row holds; `""` means "any". */
export interface HistoryControls {
  search: string;
  range: Range;
  queryType: string;
  outcome: "" | "ok" | "failed";
  app: string;
  /** Registrable domain chosen by clicking a site in the table. */
  site: string;
  /** Source id as text; "" = any. */
  source: string;
  oldestFirst: boolean;
}

export const DEFAULT_CONTROLS: HistoryControls = { search: "", range: "all", queryType: "", outcome: "", app: "", site: "", source: "", oldestFirst: false };

/** Converts the controls to the backend filter. The time range is resolved against `now`. */
export function toFilter(c: HistoryControls, now = Date.now()): HistoryFilter {
  const f: HistoryFilter = {};
  const search = c.search.trim();
  if (search) f.search = search;
  const ms = RANGES[c.range].ms;
  if (ms !== null) f.since = now - ms;
  if (c.queryType) f.queryType = Number(c.queryType);
  if (c.outcome) f.outcome = c.outcome;
  if (c.app) f.app = c.app;
  if (c.site) f.site = c.site;
  if (c.source) f.sourceId = Number(c.source);
  if (c.oldestFirst) f.oldestFirst = true;
  return f;
}

/** Live rows can be merged in only when the view is newest-first and shows everything. */
export const acceptsLiveRows = (c: HistoryControls) =>
  !c.oldestFirst && !c.search.trim() && c.range === "all" && !c.queryType && !c.outcome && !c.app && !c.site && !c.source;

/** "EVT·004213": the stable identifier shown in the record detail. */
export const eventLabel = (id: number) => `EVT·${String(id).padStart(6, "0")}`;
