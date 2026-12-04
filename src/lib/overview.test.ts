import { describe, expect, it } from "vitest";
import { fillBuckets, percent } from "./overview";

const H = 3_600_000;

describe("fillBuckets", () => {
  it("fills quiet hours with zero and keeps stored counts", () => {
    const now = 100 * H + 10;
    const out = fillBuckets([{ start: 98 * H, lookups: 5 }], H, "24h", now);
    expect(out.length).toBe(25); // 76 H .. 100 H inclusive
    expect(out[0].start).toBe(76 * H);
    expect(out.find((b) => b.start === 98 * H)?.lookups).toBe(5);
    expect(out.reduce((n, b) => n + b.lookups, 0)).toBe(5);
  });

  it("keeps a half-hour local grid", () => {
    const now = 100 * H;
    const out = fillBuckets([{ start: 99 * H + H / 2, lookups: 1 }], H, "24h", now);
    expect(out.every((b) => (b.start - H / 2) % H === 0)).toBe(true);
  });

  it("starts 'all' at the first stored bucket and is empty with no data", () => {
    expect(fillBuckets([], H, "all", 10 * H)).toEqual([]);
    expect(fillBuckets([{ start: 8 * H, lookups: 2 }], H, "all", 10 * H).map((b) => b.lookups)).toEqual([2, 0, 0]);
  });

  it("formats percentages honestly", () => {
    expect(percent(0, 0)).toBe("—");
    expect(percent(1, 8)).toBe("12.5 %");
  });
});
