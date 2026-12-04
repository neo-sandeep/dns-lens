import { describe, expect, it } from "vitest";
import { formatBytes, queryTypeName, relativeTime, stateLabel, statusText } from "./format";
import type { SourceState } from "../types";

describe("format", () => {
  it("names query types and keeps unknown numbers visible", () => {
    expect(queryTypeName(28)).toBe("AAAA");
    expect(queryTypeName(65)).toBe("HTTPS");
    expect(queryTypeName(999)).toBe("TYPE999");
    expect(queryTypeName(null)).toBe("—");
  });

  it("always shows the raw status code and highlights only clear failures", () => {
    expect(statusText(0)).toEqual({ text: "OK", failed: false });
    expect(statusText(9003)).toEqual({ text: "Name does not exist (9003)", failed: true });
    expect(statusText(424242)).toEqual({ text: "Code 424242", failed: false });
    // Logged by Windows for dual-stack lookups that succeeded via AAAA; must not look like a failure.
    expect(statusText(87)).toEqual({ text: "Invalid parameter (87)", failed: false });
    expect(statusText(null)).toEqual({ text: "—", failed: false });
  });

  it("formats relative time and sizes", () => {
    expect(relativeTime(0, 4_000)).toBe("4 s ago");
    expect(relativeTime(0, 5 * 60_000)).toBe("5 min ago");
    expect(relativeTime(10_000, 0)).toBe("0 s ago"); // clock skew never shows negative time
    expect(formatBytes(1_052_672)).toBe("1.0 MB");
  });

  it("gives every state a glyph and a word, and only running is 'ok'", () => {
    const states: SourceState[] = [
      { state: "checking" }, { state: "ready" }, { state: "running" }, { state: "stopped" },
      { state: "setup_required", detail: "" }, { state: "permission_required", detail: "" },
      { state: "degraded", detail: "" }, { state: "unavailable", detail: "" }, { state: "error", detail: "" },
    ];
    for (const s of states) {
      const l = stateLabel(s);
      expect(l.glyph).not.toBe("");
      expect(l.word).toMatch(/^[A-Z ]+$/);
      expect(l.tone === "ok").toBe(s.state === "running");
    }
  });
});
