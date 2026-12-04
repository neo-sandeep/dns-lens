import type { SourceState } from "../types";

const QUERY_TYPES: Record<number, string> = {
  1: "A", 2: "NS", 5: "CNAME", 6: "SOA", 12: "PTR", 15: "MX", 16: "TXT", 28: "AAAA",
  33: "SRV", 64: "SVCB", 65: "HTTPS", 255: "ANY",
};

export function queryTypeName(t: number | null): string {
  if (t === null) return "—";
  return QUERY_TYPES[t] ?? `TYPE${t}`;
}

// Raw Windows codes are always shown; the text is the code's documented Windows meaning, not an inference.
const STATUS: Record<number, string> = {
  0: "OK",
  87: "Invalid parameter",
  1460: "Timed out",
  9002: "Server failure",
  9003: "Name does not exist",
  9501: "No records",
  9701: "No records of this type",
  11001: "Host not found",
};

// Only codes that clearly mean "the name did not resolve" are highlighted. Windows logs other codes
// (e.g. 87 on the A half of a dual-stack lookup whose AAAA half succeeded), so they stay neutral.
const FAILURES = new Set([1460, 9002, 9003, 11001]);

export function statusText(code: number | null): { text: string; failed: boolean } {
  if (code === null) return { text: "—", failed: false };
  const meaning = STATUS[code];
  return { text: meaning ? (code === 0 ? meaning : `${meaning} (${code})`) : `Code ${code}`, failed: FAILURES.has(code) };
}

export function formatTime(ms: number, now = Date.now()): string {
  const d = new Date(ms);
  const sameDay = new Date(now).toDateString() === d.toDateString();
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
  return sameDay ? time : `${d.toLocaleDateString()} ${time}`;
}

export function relativeTime(ms: number, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 60) return `${s} s ago`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 48) return `${h} h ago`;
  return `${Math.round(h / 24)} days ago`;
}

export type Tone = "ok" | "warn" | "error" | "neutral";

/** Status is always glyph + word + tone, never color alone (FR-102). */
export function stateLabel(s: SourceState): { glyph: string; word: string; tone: Tone } {
  switch (s.state) {
    case "running":
      return { glyph: "●", word: "RUNNING", tone: "ok" };
    case "checking":
      return { glyph: "◌", word: "CHECKING", tone: "neutral" };
    case "ready":
      return { glyph: "○", word: "READY", tone: "neutral" };
    case "stopped":
      return { glyph: "■", word: "STOPPED", tone: "neutral" };
    case "setup_required":
      return { glyph: "▲", word: "SETUP REQUIRED", tone: "warn" };
    case "permission_required":
      return { glyph: "▲", word: "PERMISSION REQUIRED", tone: "warn" };
    case "degraded":
      return { glyph: "◐", word: "DEGRADED", tone: "warn" };
    case "unavailable":
      return { glyph: "✕", word: "UNAVAILABLE", tone: "error" };
    case "error":
      return { glyph: "✕", word: "ERROR", tone: "error" };
  }
}

export function formatBytes(n: number): string {
  if (n < 1024 * 1024) return `${Math.round(n / 1024)} KB`;
  return `${(n / (1024 * 1024)).toFixed(n < 10 * 1024 * 1024 ? 1 : 0)} MB`;
}
