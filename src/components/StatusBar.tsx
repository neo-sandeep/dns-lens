import { useEffect, useState } from "react";
import { formatBytes, relativeTime, stateLabel } from "../lib/format";
import type { SourceStatus } from "../types";

/** The single global place where collector state is shown (FR-003). */
export function StatusBar({ status, error }: { status: SourceStatus | null; error: string | null }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    // Skip re-rendering while hidden in the tray; the next tick after showing catches up.
    const t = setInterval(() => !document.hidden && setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);

  if (!status) {
    return (
      <footer className="statusbar">
        <span className={`state ${error ? "tone-error" : "tone-neutral"}`} role="status">
          {error ? `✕ ERROR · Collector status unavailable: ${error}` : "◌ CHECKING"}
        </span>
      </footer>
    );
  }

  const { glyph, word, tone } = stateLabel(status.state);
  const running = status.state.state === "running";
  return (
    <footer className="statusbar">
      <span className={`state tone-${tone}`} role="status">
        {glyph} {word}
      </span>
      <span>{status.sourceName}</span>
      {running && <span>{status.lastEventAt === null ? "waiting for events" : `last event ${relativeTime(status.lastEventAt, now)}`}</span>}
      {!running && status.retryInSecs !== null && <span>checks again in {status.retryInSecs} s</span>}
      <span className="push">{status.eventsStored.toLocaleString()} stored</span>
      {status.rejected > 0 && <span title="Events the source delivered that failed validation">{status.rejected} rejected</span>}
      {status.logMaxBytes !== null && <span title="Size of the Windows DNS Client log">log {formatBytes(status.logMaxBytes)}</span>}
    </footer>
  );
}
