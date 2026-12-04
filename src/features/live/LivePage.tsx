import { useEffect, useRef, useState } from "react";
import { errorMessage, onEvents, setCollecting } from "../../lib/api";
import { mergeEvents } from "../../lib/events";
import { formatTime, queryTypeName, relativeTime, stateLabel, statusText } from "../../lib/format";
import type { DnsEvent, SourceStatus } from "../../types";

export const MAX_LIVE_ROWS = 200;

/**
 * Live feed (FR-050–055). Shows only rows the collector stored; never synthesizes activity.
 * "Pause display" freezes this view only; "Stop collection" stops reading the Windows log.
 */
export function LivePage({ status }: { status: SourceStatus | null }) {
  const [rows, setRows] = useState<DnsEvent[]>([]);
  const [paused, setPaused] = useState(false);
  const [held, setHeld] = useState<DnsEvent[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const pausedRef = useRef(paused);
  pausedRef.current = paused;

  useEffect(() => {
    const unlisten = onEvents((batch) => {
      // Batches arrive at most every ~0.5 s from the collector, so each one is a single render (FR-054).
      if (pausedRef.current) setHeld((h) => mergeEvents(h, batch, null, MAX_LIVE_ROWS).rows);
      else setRows((r) => mergeEvents(r, batch, null, MAX_LIVE_ROWS).rows);
    });
    return () => void unlisten.then((f) => f());
  }, []);

  const resume = () => {
    setRows((r) => mergeEvents(r, held, null, MAX_LIVE_ROWS).rows);
    setHeld([]);
    setPaused(false);
  };

  const state = status?.state.state;
  const stopped = state === "stopped";
  const toggleCollection = async () => {
    setBusy(true);
    setError("");
    try {
      await setCollecting(stopped);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const label = status ? stateLabel(status.state) : null;
  return (
    <section aria-labelledby="live-title">
      <header className="page-header">
        <span className="label">03</span>
        <h1 id="live-title">Live</h1>
      </header>

      <div className="live-status">
        <p className="live-state">
          {label ? (
            <span className={`tone-${label.tone}`}>
              {label.glyph} {label.word}
            </span>
          ) : (
            "◌ CHECKING"
          )}{" "}
          {status && (
            <>
              · {status.sourceName} ·{" "}
              {status.lastEventAt === null ? "no events received yet" : `last event ${relativeTime(status.lastEventAt)}`}
            </>
          )}
        </p>
        <div className="actions">
          {paused ? (
            <button onClick={resume}>Resume display{held.length > 0 && ` (${held.length} new)`}</button>
          ) : (
            <button onClick={() => setPaused(true)}>Pause display</button>
          )}
          <button onClick={() => void toggleCollection()} disabled={busy || !status}>
            {stopped ? "Start collection" : "Stop collection"}
          </button>
        </div>
        <p className="muted small">
          Pause display freezes this list only; DNS Lens keeps saving lookups. Stop collection stops reading the Windows log
          until you start it again or restart DNS Lens; Windows keeps logging meanwhile and DNS Lens catches up when it starts,
          unless the log filled up in between.
        </p>
        {paused && (
          <p role="status">
            Display paused · {held.length.toLocaleString()} new {held.length === 1 ? "event" : "events"} stored since pausing
          </p>
        )}
        {error && (
          <p className="tone-error" role="alert">
            {error}
          </p>
        )}
      </div>

      {rows.length === 0 ? (
        <p className="empty">
          {stopped
            ? "Collection is stopped. Start collection to see new lookups."
            : state === "running"
              ? "Waiting for new lookups. They appear here within about a second. Earlier ones are in History."
              : "No new lookups are arriving. See the status above or the Sources page."}
        </p>
      ) : (
        <div className="table-wrap">
          <table className="events live">
            <caption className="label">Arrived since you opened this page · newest first · last {MAX_LIVE_ROWS} kept</caption>
            <thead>
              <tr className="label">
                <th scope="col">Time</th>
                <th scope="col">Site</th>
                <th scope="col">Domain</th>
                <th scope="col" className="col-type">
                  Type
                </th>
                <th scope="col">Status</th>
                <th scope="col" className="col-app">
                  Requesting app (from Windows)
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((e) => {
                const st = statusText(e.statusCode);
                return (
                  <tr key={e.id}>
                    <td className="mono">{formatTime(e.observedAt)}</td>
                    <td className="site">{e.site ?? <span className="muted">—</span>}</td>
                    <td className="domain" title={e.domain}>
                      {e.domain}
                    </td>
                    <td className="mono col-type">{queryTypeName(e.queryType)}</td>
                    <td className={st.failed ? "status-failed" : undefined}>{st.text}</td>
                    <td className={`col-app ${e.app ? "mono" : "muted"}`}>{e.app ?? "unknown"}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
