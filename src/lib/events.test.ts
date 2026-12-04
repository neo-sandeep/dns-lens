import { describe, expect, it } from "vitest";
import { mergeEvents } from "./events";
import type { DnsEvent } from "../types";

// Test fixtures only — never used by the app.
const ev = (id: number, observedAt: number): DnsEvent => ({
  id, observedAt, domain: "fixture.example", queryType: 1, statusCode: 0, answers: null, app: null, sourceId: 1, site: null,
});

describe("mergeEvents", () => {
  it("prepends new rows, newest first, and drops duplicates", () => {
    const current = [ev(2, 200), ev(1, 100)];
    const { rows } = mergeEvents(current, [ev(2, 200), ev(3, 300)], null);
    expect(rows.map((r) => r.id)).toEqual([3, 2, 1]);
  });

  it("keeps order when an older backfilled row arrives", () => {
    const { rows } = mergeEvents([ev(5, 500), ev(4, 400)], [ev(9, 450)], null);
    expect(rows.map((r) => r.id)).toEqual([5, 9, 4]);
  });

  it("returns the same array when nothing is new", () => {
    const current = [ev(1, 100)];
    expect(mergeEvents(current, [ev(1, 100)], null).rows).toBe(current);
  });

  it("caps rows and moves the cursor so dropped rows can be reloaded", () => {
    const { rows, next } = mergeEvents([ev(2, 200), ev(1, 100)], [ev(3, 300)], null, 2);
    expect(rows.map((r) => r.id)).toEqual([3, 2]);
    expect(next).toEqual({ observedAt: 200, id: 2 });
  });
});
