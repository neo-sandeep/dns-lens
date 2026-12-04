import { describe, expect, it } from "vitest";
import { acceptsLiveRows, DEFAULT_CONTROLS, eventLabel, toFilter } from "./history";

describe("history controls", () => {
  it("sends nothing for the default view", () => {
    expect(toFilter(DEFAULT_CONTROLS)).toEqual({});
    expect(acceptsLiveRows(DEFAULT_CONTROLS)).toBe(true);
  });

  it("maps every control and resolves the range against now", () => {
    const c = { search: "  example ", range: "1h" as const, queryType: "28", outcome: "failed" as const, app: "chrome.exe", site: "example.com", source: "2", oldestFirst: true };
    expect(toFilter(c, 10_000_000)).toEqual({
      search: "example",
      since: 10_000_000 - 3_600_000,
      queryType: 28,
      outcome: "failed",
      app: "chrome.exe",
      site: "example.com",
      sourceId: 2,
      oldestFirst: true,
    });
  });

  it("stops merging live rows once any filter or sort applies", () => {
    expect(acceptsLiveRows({ ...DEFAULT_CONTROLS, search: "a" })).toBe(false);
    expect(acceptsLiveRows({ ...DEFAULT_CONTROLS, search: "   " })).toBe(true);
    expect(acceptsLiveRows({ ...DEFAULT_CONTROLS, oldestFirst: true })).toBe(false);
    expect(acceptsLiveRows({ ...DEFAULT_CONTROLS, range: "24h" })).toBe(false);
    expect(acceptsLiveRows({ ...DEFAULT_CONTROLS, site: "reddit.com" })).toBe(false);
  });

  it("pads the event label", () => {
    expect(eventLabel(4213)).toBe("EVT·004213");
    expect(eventLabel(12345678)).toBe("EVT·12345678");
  });
});
