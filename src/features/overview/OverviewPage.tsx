import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage, listEvents, onEvents, onHistoryChanged, overview } from "../../lib/api";
import { formatTime, queryTypeName, relativeTime, stateLabel } from "../../lib/format";
import { fillBuckets, percent, RANGE_LABELS } from "../../lib/overview";
import type { DnsEvent, Overview, OverviewRange, SourceStatus } from "../../types";
import { ActivityChart } from "./ActivityChart";

const TOP_SITES = 10;
const REFRESH_MS = 10_000; // FR-036: live updates refresh the aggregates at most this often

export const historyLinkForSite = (site: string) => `#history?site=${encodeURIComponent(site)}`;

export function OverviewPage({ status }: { status: SourceStatus | null }) {
  const [range, setRange] = useState<OverviewRange>("24h");
  const [browsersOnly, setBrowsersOnly] = useState(false);
  const [data, setData] = useState<Overview | null>(null);
  const [recent, setRecent] = useState<DnsEvent[]>([]);
  const [error, setError] = useState("");
  const [showAll, setShowAll] = useState(false);
  const request = useRef(0);

  const load = useCallback(async () => {
    const id = ++request.current;
    try {
      const [o, r] = await Promise.all([overview(range, browsersOnly), listEvents({}, null, 8)]);
      if (id !== request.current) return;
      setData(o);
      setRecent(r.events);
      setError("");
    } catch (e) {
      if (id === request.current) setError(errorMessage(e));
    }
  }, [range, browsersOnly]);

  useEffect(() => {
    setData(null);
    void load();
  }, [load]);

  // New events mark the numbers stale; refresh at most every REFRESH_MS instead of on every batch.
  useEffect(() => {
    let stale = false;
    const unlisten = onEvents(() => (stale = true));
    const unlistenChanged = onHistoryChanged(() => void load()); // imports and deletions
    const t = setInterval(() => {
      if (stale && !document.hidden) {
        stale = false;
        void load();
      }
    }, REFRESH_MS);
    return () => {
      clearInterval(t);
      void unlisten.then((f) => f());
      void unlistenChanged.then((f) => f());
    };
  }, [load]);

  const scope = `${RANGE_LABELS[range]} · ${browsersOnly ? "browsers only (Chrome, Edge, Firefox…)" : "all apps"}`;
  const sites = data ? (showAll ? data.sites : data.sites.slice(0, TOP_SITES)) : [];
  const maxSite = data?.sites[0]?.lookups ?? 1;
  const label = status ? stateLabel(status.state) : null;

  return (
    <section aria-labelledby="overview-title">
      <header className="page-header">
        <span className="label">01</span>
        <h1 id="overview-title">Overview</h1>
        <div className="header-controls">
          <label className="check">
            <input type="checkbox" checked={browsersOnly} onChange={(e) => setBrowsersOnly(e.target.checked)} />
            Browsers only
          </label>
          <select aria-label="Time range" value={range} onChange={(e) => setRange(e.target.value as OverviewRange)}>
            {Object.entries(RANGE_LABELS).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </select>
        </div>
      </header>

      {status && label && (
        <p className="overview-status">
          <span className={`tone-${label.tone}`}>
            {label.glyph} {label.word}
          </span>{" "}
          · {status.sourceName} ·{" "}
          {status.lastEventAt === null ? "no events received yet" : `last event ${relativeTime(status.lastEventAt)}`}
          {status.state.state === "setup_required" && (
            <>
              {" "}
              · <a href="#sources">Set up on the Sources page</a>
            </>
          )}
        </p>
      )}

      {error && (
        <div className="notice is-error" role="alert">
          <h2>The overview could not be loaded</h2>
          <p>{error}</p>
          <button onClick={() => void load()}>Retry</button>
        </div>
      )}
      {!data && !error && <p className="empty">Loading overview…</p>}

      {data && (
        <>
          <p className="label scope">Scope: {scope}</p>
          <dl className="metrics">
            <div>
              <dt className="label">Lookups</dt>
              <dd>{data.lookups.toLocaleString()}</dd>
            </div>
            <div>
              <dt className="label" title="Registrable domains, e.g. www.reddit.com and old.reddit.com count as one: reddit.com">
                Sites
              </dt>
              <dd>{data.uniqueSites.toLocaleString()}</dd>
            </div>
            <div>
              <dt className="label" title="Distinct full names (FR-031)">
                Names
              </dt>
              <dd>{data.uniqueDomains.toLocaleString()}</dd>
            </div>
            <div>
              <dt className="label" title="Lookups whose name did not resolve">
                Did not resolve
              </dt>
              <dd>{percent(data.failed, data.lookups)}</dd>
            </div>
          </dl>

          {data.lookups === 0 ? (
            <p className="empty">
              No lookups in this scope.
              {browsersOnly && " If browser lookups never appear, turn on browser coverage on the Sources page."}
            </p>
          ) : (
            <>
              <ActivityChart
                buckets={fillBuckets(data.activity, data.bucketMs, range)}
                bucketMs={data.bucketMs}
                caption={`Activity · ${RANGE_LABELS[range]} · ${data.bucketMs <= 3_600_000 ? "hourly" : "daily"} · local time`}
              />

              <div className="overview-grid">
                <div>
                  <h2 className="label">Sites looked up · most first</h2>
                  <ol className="bars">
                    {sites.map((s) => (
                      <li key={s.site}>
                        <a href={historyLinkForSite(s.site)} title={`Show ${s.site} in History`} className="bar-name mono">
                          {s.site}
                        </a>
                        <span className="bar-track" aria-hidden="true">
                          <span className="bar-fill" style={{ width: `${Math.max(1, (100 * s.lookups) / maxSite)}%` }} />
                        </span>
                        <span className="bar-value mono">{s.lookups.toLocaleString()}</span>
                        {showAll && (
                          <span className="bar-meta muted">
                            {s.names} {s.names === 1 ? "name" : "names"} · last {formatTime(s.lastSeen)}
                          </span>
                        )}
                      </li>
                    ))}
                  </ol>
                  {data.sites.length > TOP_SITES && (
                    <button onClick={() => setShowAll((v) => !v)}>
                      {showAll ? `Show top ${TOP_SITES}` : `Show all ${data.uniqueSites.toLocaleString()} sites`}
                    </button>
                  )}
                  {showAll && data.sitesTruncated && <p className="muted">Showing the first 1,000 sites.</p>}
                  <p className="muted small">
                    A lookup means a name was requested, not that a page was opened: pages also look up ad, image and video hosts
                    (YouTube video comes from googlevideo.com). Single-label names such as wpad are in History only.
                  </p>
                </div>
                <div>
                  <h2 className="label">Recent events · all apps</h2>
                  <ul className="recent">
                    {recent.map((e) => (
                      <li key={e.id}>
                        <span className="mono muted">{formatTime(e.observedAt)}</span> <span className="mono">{e.domain}</span>{" "}
                        <span className="mono muted">{queryTypeName(e.queryType)}</span>
                      </li>
                    ))}
                  </ul>
                  <a href="#history">Open History</a>
                </div>
              </div>
            </>
          )}
        </>
      )}
    </section>
  );
}
