import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage, exportEvents, filterOptions, listEvents, onEvents, onHistoryChanged } from "../../lib/api";
import { MAX_ROWS_IN_VIEW, mergeEvents } from "../../lib/events";
import { formatTime, queryTypeName, statusText } from "../../lib/format";
import { acceptsLiveRows, DEFAULT_CONTROLS, RANGES, toFilter, type HistoryControls, type Range } from "../../lib/history";
import type { Cursor, DnsEvent, FileFormat, FilterOptions, SourceStatus } from "../../types";
import { RecordDetail } from "./RecordDetail";
import { SourceNotice } from "./SourceNotice";

type Phase = "loading" | "ready" | "error";
const SEARCH_DEBOUNCE_MS = 250;

export function HistoryPage({ status }: { status: SourceStatus | null }) {
  const [controls, setControls] = useState<HistoryControls>(DEFAULT_CONTROLS);
  const [searchText, setSearchText] = useState("");
  const [rows, setRows] = useState<DnsEvent[]>([]);
  const [next, setNext] = useState<Cursor | null>(null);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState("");
  const [loadingMore, setLoadingMore] = useState(false);
  const [pending, setPending] = useState(0);
  const [options, setOptions] = useState<FilterOptions>({ queryTypes: [], apps: [], sources: [] });
  const [exportMsg, setExportMsg] = useState("");
  const [selected, setSelected] = useState<number | null>(null);
  const request = useRef(0); // ignores responses to superseded queries
  const controlsRef = useRef(controls);
  controlsRef.current = controls;

  const set = <K extends keyof HistoryControls>(k: K, v: HistoryControls[K]) => setControls((c) => ({ ...c, [k]: v }));

  useEffect(() => {
    const t = setTimeout(() => setControls((c) => (c.search === searchText ? c : { ...c, search: searchText })), SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(t);
  }, [searchText]);

  // Overview links here as "#history?site=reddit.com": apply it as the site filter, then drop it from the URL.
  useEffect(() => {
    const apply = () => {
      const [page, query] = window.location.hash.split("?");
      const site = new URLSearchParams(query ?? "").get("site");
      if (page !== "#history" || !site) return;
      setSearchText("");
      setControls({ ...DEFAULT_CONTROLS, site: site.slice(0, 253).toLowerCase() });
      window.history.replaceState(null, "", "#history");
    };
    apply();
    window.addEventListener("hashchange", apply);
    return () => window.removeEventListener("hashchange", apply);
  }, []);

  const load = useCallback(async () => {
    const id = ++request.current;
    setPhase("loading");
    setPending(0);
    try {
      const page = await listEvents(toFilter(controlsRef.current), null);
      if (id !== request.current) return;
      setRows(page.events);
      setNext(page.next);
      setPhase("ready");
      filterOptions().then(setOptions, () => {}); // options are a convenience; filtering works without them
    } catch (e) {
      if (id !== request.current) return;
      setError(errorMessage(e));
      setPhase("error");
    }
  }, []);

  useEffect(() => void load(), [controls, load]);
  useEffect(() => {
    const unlisten = onHistoryChanged(() => void load());
    return () => void unlisten.then((f) => f());
  }, [load]);

  // FR-076: exports exactly what the current filters match (all stored rows when none are set).
  const exportView = async (format: FileFormat) => {
    setExportMsg("");
    try {
      const r = await exportEvents(format, toFilter(controlsRef.current));
      if (r) setExportMsg(`Saved ${r.rows.toLocaleString()} ${r.rows === 1 ? "record" : "records"} to ${r.file}.`);
    } catch (e) {
      setExportMsg(errorMessage(e));
    }
  };

  // The database may not exist yet on first launch; retry once the collector is running.
  const running = status?.state.state === "running";
  useEffect(() => {
    if (running && phase === "error") void load();
  }, [running, phase, load]);

  useEffect(() => {
    const unlisten = onEvents((batch) => {
      // A filtered or oldest-first view cannot place live rows correctly, so it offers a refresh instead.
      if (!acceptsLiveRows(controlsRef.current)) {
        setPending((n) => n + batch.length);
        return;
      }
      setRows((prev) => {
        const merged = mergeEvents(prev, batch, null);
        if (merged.next) setNext(merged.next);
        return merged.rows;
      });
    });
    return () => void unlisten.then((f) => f());
  }, []);

  const loadMore = async () => {
    if (!next) return;
    const id = request.current;
    setLoadingMore(true);
    try {
      const page = await listEvents(toFilter(controlsRef.current), next);
      if (id !== request.current) return;
      // Keyset pages continue in the view's own order, so appending keeps it sorted.
      setRows((prev) => {
        const seen = new Set(prev.map((r) => r.id));
        return [...prev, ...page.events.filter((r) => !seen.has(r.id))];
      });
      setNext(page.next);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoadingMore(false);
    }
  };

  const closeDetail = useCallback(() => setSelected(null), []);
  const filtered = !acceptsLiveRows({ ...controls, oldestFirst: false });
  const atCap = rows.length >= MAX_ROWS_IN_VIEW;

  return (
    <section aria-labelledby="history-title" className={selected === null ? "history" : "history has-detail"}>
      <div className="history-main">
        <header className="page-header">
          <span className="label">02</span>
          <h1 id="history-title">History</h1>
          {status && <span className="count">{status.eventsStored.toLocaleString()} stored</span>}
        </header>

        <SourceNotice status={status} />

        {status && (
          <details className="coverage">
            <summary>What this source can and cannot see</summary>
            <p>{status.coverage}</p>
            <p>A DNS lookup shows that a name was looked up. It does not show full web addresses, page content or whether a page was opened.</p>
          </details>
        )}

        <div className="filters" role="search">
          <input
            type="search"
            className="search"
            placeholder="Search domains"
            aria-label="Search domains"
            maxLength={253}
            value={searchText}
            onChange={(e) => setSearchText(e.target.value)}
          />
          <label>
            <span className="label">Time</span>
            <select value={controls.range} onChange={(e) => set("range", e.target.value as Range)}>
              {Object.entries(RANGES).map(([k, r]) => (
                <option key={k} value={k}>
                  {r.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="label">Type</span>
            <select value={controls.queryType} onChange={(e) => set("queryType", e.target.value)}>
              <option value="">Any</option>
              {options.queryTypes.map((t) => (
                <option key={t} value={t}>
                  {queryTypeName(t)}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="label">Status</span>
            <select value={controls.outcome} onChange={(e) => set("outcome", e.target.value as HistoryControls["outcome"])}>
              <option value="">Any</option>
              <option value="ok">OK</option>
              <option value="failed">Did not resolve</option>
            </select>
          </label>
          <label>
            <span className="label">App</span>
            <select value={controls.app} onChange={(e) => set("app", e.target.value)}>
              <option value="">Any</option>
              {options.apps.map((a) => (
                <option key={a} value={a}>
                  {a}
                </option>
              ))}
            </select>
          </label>
          {options.sources.length > 1 && (
            <label>
              <span className="label">Source</span>
              <select value={controls.source} onChange={(e) => set("source", e.target.value)}>
                <option value="">Any</option>
                {options.sources.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {controls.site && (
            <button className="chip" onClick={() => set("site", "")} aria-label={`Remove site filter ${controls.site}`}>
              Site: {controls.site} ✕
            </button>
          )}
          {filtered && (
            <button
              onClick={() => {
                setSearchText("");
                setControls((c) => ({ ...DEFAULT_CONTROLS, oldestFirst: c.oldestFirst }));
              }}
            >
              Clear filters
            </button>
          )}
        </div>

        <div className="actions export-row">
          <span className="label">{filtered ? "Export matching records" : "Export all records"}</span>
          <button onClick={() => void exportView("csv")}>CSV…</button>
          <button onClick={() => void exportView("json")}>JSON…</button>
          {exportMsg && (
            <span role="status" className="muted">
              {exportMsg}
            </span>
          )}
        </div>

        {pending > 0 && (
          <p className="pending" role="status">
            {pending.toLocaleString()} new {pending === 1 ? "event" : "events"} stored since this view loaded.{" "}
            <button onClick={() => void load()}>Refresh</button>
          </p>
        )}

        {phase === "loading" && <p className="empty">Loading history…</p>}

        {phase === "error" && (
          <div className="notice is-error" role="alert">
            <h2>History could not be loaded</h2>
            <p>{error}</p>
            <button onClick={() => void load()}>Retry</button>
          </div>
        )}

        {phase === "ready" && rows.length === 0 && (
          <p className="empty">
            {filtered
              ? "No stored events match these filters."
              : running
                ? "No DNS events received yet. New lookups appear here within about a second."
                : "No DNS events are stored."}
          </p>
        )}

        {phase === "ready" && rows.length > 0 && (
          <>
            <div className="table-wrap">
              <table className="events">
                <caption className="label">
                  {controls.oldestFirst ? "Oldest first" : "Newest first"} · times in your local time zone · select a domain for details
                </caption>
                <thead>
                  <tr className="label">
                    <th scope="col" aria-sort={controls.oldestFirst ? "ascending" : "descending"}>
                      <button className="sort" onClick={() => set("oldestFirst", !controls.oldestFirst)}>
                        Time {controls.oldestFirst ? "↑" : "↓"}
                      </button>
                    </th>
                    <th scope="col" title="Registrable domain: www.reddit.com and old.reddit.com are both reddit.com">
                      Site
                    </th>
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
                      <tr key={e.id} className={e.id === selected ? "is-selected" : undefined} onClick={() => setSelected(e.id)}>
                        <td className="mono">{formatTime(e.observedAt)}</td>
                        <td className="site">
                          {e.site ? (
                            <button
                              className="row-link"
                              title={`Show only ${e.site}`}
                              onClick={(ev) => {
                                ev.stopPropagation();
                                set("site", e.site ?? "");
                              }}
                            >
                              {e.site}
                            </button>
                          ) : (
                            <span className="muted" title="A single-label name such as wpad has no site">
                              —
                            </span>
                          )}
                        </td>
                        <td className="domain" title={e.domain}>
                          <button className="row-link" aria-pressed={e.id === selected}>
                            {e.domain}
                          </button>
                        </td>
                        <td className="mono col-type">{queryTypeName(e.queryType)}</td>
                        <td className={st.failed ? "status-failed" : undefined}>{st.text}</td>
                        <td
                          className={`col-app ${e.app ? "mono" : "muted"}`}
                          title={e.app ? undefined : "Windows did not identify an app that was still running"}
                        >
                          {e.app ?? "unknown"}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            {next && !atCap && (
              <button className="load-more" onClick={() => void loadMore()} disabled={loadingMore}>
                {loadingMore ? "Loading…" : controls.oldestFirst ? "Load newer events" : "Load older events"}
              </button>
            )}
            {next && atCap && (
              <p className="muted">
                Showing the first {MAX_ROWS_IN_VIEW.toLocaleString()} matching events. Narrow the search or time range to see others.
              </p>
            )}
          </>
        )}
      </div>
      {selected !== null && <RecordDetail id={selected} onClose={closeDetail} />}
    </section>
  );
}
