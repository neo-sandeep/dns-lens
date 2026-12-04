import { useCallback, useEffect, useState } from "react";
import { errorMessage, onHistoryChanged, overview } from "../../lib/api";
import { queryTypeName } from "../../lib/format";
import { percent, RANGE_LABELS } from "../../lib/overview";
import type { Overview, OverviewRange, Share } from "../../types";

/** Analytics (FR-060–065): distributions for one stated scope, each as direct-labelled bars. */
export function AnalyticsPage() {
  const [range, setRange] = useState<OverviewRange>("7d");
  const [browsersOnly, setBrowsersOnly] = useState(false);
  const [data, setData] = useState<Overview | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    overview(range, browsersOnly).then(
      (o) => {
        setData(o);
        setError("");
      },
      (e) => setError(errorMessage(e)),
    );
  }, [range, browsersOnly]);
  useEffect(() => {
    setData(null);
    load();
  }, [load]);
  useEffect(() => {
    const unlisten = onHistoryChanged(load);
    return () => void unlisten.then((f) => f());
  }, [load]);

  return (
    <section aria-labelledby="analytics-title">
      <header className="page-header">
        <span className="label">04</span>
        <h1 id="analytics-title">Analytics</h1>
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

      {error && (
        <div className="notice is-error" role="alert">
          <h2>Analytics could not be loaded</h2>
          <p>{error}</p>
          <button onClick={load}>Retry</button>
        </div>
      )}
      {!data && !error && <p className="empty">Loading analytics…</p>}
      {data && (
        <>
          <p className="label scope">
            Scope: {RANGE_LABELS[range]} · {browsersOnly ? "browsers only" : "all apps"} · {data.lookups.toLocaleString()} stored lookups
          </p>
          {data.lookups === 0 ? (
            <p className="empty">No lookups in this scope.</p>
          ) : (
            <div className="overview-grid">
              <Distribution
                title="Query types"
                help="What kind of record was asked for: A = IPv4 address, AAAA = IPv6 address, HTTPS = connection hints, CNAME = alias."
                shares={data.queryTypes}
                total={data.lookups}
                name={(k) => (k === null ? "Not provided by source" : queryTypeName(k))}
              />
              <Distribution
                title="Requesting apps (from Windows)"
                help="The program Windows reported for each lookup. Imported records have no app and count as unknown. Only the top 15 are listed."
                shares={data.apps}
                total={data.lookups}
                name={(k) => k ?? "unknown"}
              />
            </div>
          )}
          <p className="muted small">
            These counts cover what DNS Lens stored in the chosen range: lookups collected on this computer plus any imported files. They are not a view of your whole network.
          </p>
        </>
      )}
    </section>
  );
}

function Distribution<K extends string | number | null>({
  title,
  help,
  shares,
  total,
  name,
}: {
  title: string;
  help: string;
  shares: Share<K>[];
  total: number;
  name: (k: K) => string;
}) {
  const max = shares[0]?.lookups ?? 1;
  return (
    <div>
      <h2 className="label">{title}</h2>
      <p className="muted small">{help}</p>
      <ol className="bars">
        {shares.map((s) => (
          <li key={String(s.key)}>
            <span className={`bar-name mono${s.key === null ? " muted" : ""}`}>{name(s.key)}</span>
            <span className="bar-track" aria-hidden="true">
              <span className="bar-fill" style={{ width: `${Math.max(1, (100 * s.lookups) / max)}%` }} />
            </span>
            <span className="bar-value mono" title={`${s.lookups.toLocaleString()} lookups`}>
              {percent(s.lookups, total)}
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}
