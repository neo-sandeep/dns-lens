import { useEffect, useState } from "react";
import { StatusBar } from "../components/StatusBar";
import { HistoryPage } from "../features/history/HistoryPage";
import { SourcesPage } from "../features/sources/SourcesPage";
import { OverviewPage } from "../features/overview/OverviewPage";
import { LivePage } from "../features/live/LivePage";
import { AnalyticsPage } from "../features/analytics/AnalyticsPage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { errorMessage, getStatus, onStatus } from "../lib/api";
import type { SourceStatus } from "../types";

// FR-002. `phase` marks pages not built yet; they say so instead of showing placeholder data.
const PAGES = [
  { id: "overview", title: "Overview", phase: null },
  { id: "history", title: "History", phase: null },
  { id: "live", title: "Live", phase: null },
  { id: "analytics", title: "Analytics", phase: null },
  { id: "sources", title: "Sources", phase: null },
  { id: "settings", title: "Settings", phase: null },
] as const;
type PageId = (typeof PAGES)[number]["id"];

// "#history?site=reddit.com" opens History filtered to a site (links from Overview).
const pageFromHash = (): PageId => PAGES.find((p) => `#${p.id}` === window.location.hash.split("?")[0])?.id ?? "overview";

export function App() {
  const [status, setStatus] = useState<SourceStatus | null>(null);
  const [statusError, setStatusError] = useState<string | null>(null);
  const [page, setPage] = useState<PageId>(pageFromHash);

  useEffect(() => {
    let live = true;
    getStatus()
      .then((s) => live && setStatus(s))
      .catch((e) => live && setStatusError(errorMessage(e)));
    const unlisten = onStatus((s) => setStatus(s));
    const onHash = () => setPage(pageFromHash());
    window.addEventListener("hashchange", onHash);
    return () => {
      live = false;
      window.removeEventListener("hashchange", onHash);
      void unlisten.then((f) => f());
    };
  }, []);

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Primary">
        <p className="wordmark">DNS LENS</p>
        <ul className="nav">
          {PAGES.map((p, i) => (
            <li key={p.id}>
              <a href={`#${p.id}`} aria-current={p.id === page ? "page" : undefined} title={p.title}>
                <span className="label">{String(i + 1).padStart(2, "0")}</span>
                <span className="nav-text">{p.title}</span>
              </a>
            </li>
          ))}
        </ul>
      </nav>
      <main className="main">
        {/* History stays mounted so its search, filters and scroll survive navigation (FR-004). */}
        <div hidden={page !== "history"}>
          <HistoryPage status={status} />
        </div>
        {page === "overview" && <OverviewPage status={status} />}
        {page === "live" && <LivePage status={status} />}
        {page === "analytics" && <AnalyticsPage />}
        {page === "sources" && <SourcesPage status={status} />}
        {page === "settings" && <SettingsPage />}
        {PAGES.map((p, i) =>
          p.id === page && p.phase !== null ? (
            <section key={p.id} aria-labelledby="planned-title">
              <header className="page-header">
                <span className="label">{String(i + 1).padStart(2, "0")}</span>
                <h1 id="planned-title">{p.title}</h1>
              </header>
              <p className="empty">This page is not built yet. It is planned for Phase {p.phase}. History shows every stored record today.</p>
            </section>
          ) : null,
        )}
      </main>
      <StatusBar status={status} error={statusError} />
    </div>
  );
}
