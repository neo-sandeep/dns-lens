import type { Cursor, DnsEvent } from "../types";

export const MAX_ROWS_IN_VIEW = 2000;

const newestFirst = (a: DnsEvent, b: DnsEvent) => b.observedAt - a.observedAt || b.id - a.id;

/**
 * Merges live rows into the newest-first list: drops duplicates (a row can arrive both in the
 * first page and in a live batch), keeps order even for backfilled older rows, and caps memory.
 * When rows are dropped, `next` moves to the last kept row so "Load older" fetches them again.
 */
export function mergeEvents(
  current: DnsEvent[],
  incoming: DnsEvent[],
  next: Cursor | null,
  cap = MAX_ROWS_IN_VIEW,
): { rows: DnsEvent[]; next: Cursor | null } {
  const seen = new Set(current.map((r) => r.id));
  const fresh = incoming.filter((r) => !seen.has(r.id));
  if (fresh.length === 0) return { rows: current, next };
  const all = [...fresh, ...current].sort(newestFirst);
  if (all.length <= cap) return { rows: all, next };
  const rows = all.slice(0, cap);
  const last = rows[rows.length - 1];
  return { rows, next: { observedAt: last.observedAt, id: last.id } };
}
