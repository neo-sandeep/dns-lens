import { useCallback, useEffect, useState } from "react";
import { browserCoverage, enableDnsLog, errorCode, errorMessage, exportDiagnostics, listGaps, setBrowserCoverage } from "../../lib/api";
import { formatBytes, formatTime, relativeTime, stateLabel } from "../../lib/format";
import type { BrowserCoverage, Coverage, SourceStatus, StoredGap } from "../../types";
import { ENABLE_COMMAND } from "../history/SourceNotice";

// Mirrors LARGE_LOG_BYTES in src-tauri/src/setup/dns_log.rs.
export const LARGE_LOG_BYTES = 32 * 1024 * 1024;

type Outcome = { tone: "ok" | "warn" | "error"; text: string } | null;

const COVERAGE_TEXT: Record<Coverage, string> = {
  on: "On — page lookups go through Windows and appear in History",
  off: "Off — page lookups bypass Windows and are not seen",
  partial: "Partly on — turn it on again or undo to finish",
  managed_elsewhere: "Set by someone else (your organization or another tool). DNS Lens will not change it.",
};

export function SourcesPage({ status }: { status: SourceStatus | null }) {
  return (
    <section aria-labelledby="sources-title">
      <header className="page-header">
        <span className="label">05</span>
        <h1 id="sources-title">Sources</h1>
      </header>
      {status ? (
        <>
          <SourceCard status={status} />
          <LoggingSetup status={status} />
          <BrowserSetup />
          <Diagnostics status={status} />
        </>
      ) : (
        <p className="empty">Checking the DNS source…</p>
      )}
    </section>
  );
}

function SourceCard({ status }: { status: SourceStatus }) {
  const { glyph, word, tone } = stateLabel(status.state);
  const logOn = status.state.state !== "setup_required";
  return (
    <div className="panel">
      <h2 className="label">Source</h2>
      <dl className="spec">
        <div className="spec-row">
          <dt className="label">Name</dt>
          <dd>{status.sourceName} (this computer only)</dd>
        </div>
        <div className="spec-row">
          <dt className="label">State</dt>
          <dd className={`tone-${tone}`}>
            {glyph} {word}
          </dd>
        </div>
        <div className="spec-row">
          <dt className="label">Windows log</dt>
          <dd>
            {logOn ? "On" : "Off"}
            {status.logMaxBytes !== null && ` · ${formatBytes(status.logMaxBytes)}, oldest entries overwritten when full`}
          </dd>
        </div>
        <div className="spec-row">
          <dt className="label">Last event</dt>
          <dd>{status.lastEventAt === null ? "None received yet" : `${formatTime(status.lastEventAt)} (${relativeTime(status.lastEventAt)})`}</dd>
        </div>
        <div className="spec-row">
          <dt className="label">Stored</dt>
          <dd className="mono">
            {status.eventsStored.toLocaleString()} events{status.rejected > 0 && ` · ${status.rejected} rejected by validation`}
          </dd>
        </div>
      </dl>
      <p>{status.coverage}</p>
      <p>History starts when Windows DNS logging is turned on. Lookups from before that were never recorded and cannot be recovered.</p>
    </div>
  );
}

export function LoggingSetup({ status }: { status: SourceStatus }) {
  const [large, setLarge] = useState(false);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<Outcome>(null);
  const needsEnable = status.state.state === "setup_required";
  const canGrow = !needsEnable && status.logMaxBytes !== null && status.logMaxBytes < LARGE_LOG_BYTES;
  if (!needsEnable && !canGrow && !outcome) return null;

  const run = async (increaseSize: boolean) => {
    setBusy(true);
    setOutcome(null);
    try {
      await enableDnsLog(increaseSize);
      setOutcome({ tone: "ok", text: "Done. DNS Lens is checking the log again now." });
    } catch (e) {
      setOutcome({ tone: errorCode(e) === "declined" ? "warn" : "error", text: errorMessage(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="panel">
      <h2 className="label">Windows DNS logging</h2>
      {needsEnable && (
        <>
          <p>
            Windows does not record DNS lookups until this log is turned on. Turning it on is a one-time change: Windows asks you for
            administrator approval, then DNS Lens runs exactly this command:
          </p>
          <p className="command">
            <code>{large ? `${ENABLE_COMMAND} /ms:${LARGE_LOG_BYTES}` : ENABLE_COMMAND}</code>
          </p>
          <label className="check">
            <input type="checkbox" checked={large} onChange={(e) => setLarge(e.target.checked)} />
            Also increase the log to 32 MB, so more lookups survive while DNS Lens is closed (the default 1 MB holds roughly 70).
          </label>
          <button onClick={() => void run(large)} disabled={busy}>
            {busy ? "Waiting for approval…" : "Turn on logging…"}
          </button>
        </>
      )}
      {canGrow && (
        <>
          <p>
            The log is {formatBytes(status.logMaxBytes ?? 0)}. Windows overwrites the oldest lookups when it is full, so lookups made while
            DNS Lens is closed may be lost. 32 MB keeps far more. Windows asks for administrator approval.
          </p>
          <button onClick={() => void run(true)} disabled={busy}>
            {busy ? "Waiting for approval…" : "Increase log to 32 MB…"}
          </button>
        </>
      )}
      {outcome && (
        <p className={`tone-${outcome.tone}`} role="status">
          {outcome.text}
        </p>
      )}
    </div>
  );
}

function BrowserSetup() {
  const [list, setList] = useState<BrowserCoverage[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [changed, setChanged] = useState(false);

  useEffect(() => {
    browserCoverage().then(setList, (e) => setError(errorMessage(e)));
  }, []);

  const change = async (on: boolean) => {
    setBusy(true);
    setError("");
    try {
      setList(await setBrowserCoverage(on));
      setChanged(true);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const canTurnOn = list?.some((b) => b.coverage === "off" || b.coverage === "partial");
  const canUndo = list?.some((b) => b.coverage === "on" || b.coverage === "partial");
  return (
    <div className="panel">
      <h2 className="label">Browser coverage · Chrome and Edge</h2>
      <p>
        By default Chrome and Edge look up names themselves, so sites you open in them (reddit.com, youtube.com…) never reach the Windows
        log. This optional step makes them use Windows instead. It sets two browser policies for <strong>every account on this computer</strong>
        ; Windows asks for administrator approval to turn it on and again to undo it:
      </p>
      <ul className="plain">
        <li>
          <span className="mono">BuiltInDnsClientEnabled = 0</span> — use the Windows DNS resolver.
        </li>
        <li>
          <span className="mono">DnsOverHttpsMode = off</span> — turns off the browser's own Secure DNS. Windows-level encrypted DNS, if
          you use it, keeps working and is still recorded.
        </li>
      </ul>
      <p>
        Because these are browser policies, Chrome and Edge show <em>"Managed by your organization"</em> while they are set. Undo removes
        only the values DNS Lens wrote. Restart the browsers after either change.
      </p>
      {list && (
        <dl className="spec">
          {list.map((b) => (
            <div key={b.browser} className="spec-row">
              <dt className="label">{b.browser}</dt>
              <dd className={b.coverage === "on" ? "tone-ok" : b.coverage === "off" ? undefined : "tone-warn"}>{COVERAGE_TEXT[b.coverage]}</dd>
            </div>
          ))}
        </dl>
      )}
      {!list && !error && <p className="muted">Checking browser settings…</p>}
      <div className="actions">
        {canTurnOn && (
          <button onClick={() => void change(true)} disabled={busy}>
            {busy ? "Waiting for approval…" : "Turn on browser coverage…"}
          </button>
        )}
        {canUndo && (
          <button onClick={() => void change(false)} disabled={busy}>
            {busy ? "Waiting for approval…" : "Undo browser coverage…"}
          </button>
        )}
      </div>
      {changed && !error && <p role="status">Saved. Close and reopen Chrome and Edge for the change to take effect.</p>}
      {error && (
        <p className="tone-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export function Diagnostics({ status }: { status: SourceStatus }) {
  const [gaps, setGaps] = useState<StoredGap[] | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => {
    setError("");
    listGaps().then(setGaps, (e) => setError(errorMessage(e)));
  }, []);
  useEffect(load, [load]);
  const [saved, setSaved] = useState("");
  const save = async () => {
    setSaved("");
    try {
      const file = await exportDiagnostics();
      if (file) setSaved(`Saved to ${file}.`);
    } catch (e) {
      setSaved(errorMessage(e));
    }
  };

  return (
    <div className="panel">
      <h2 className="label">Diagnostics</h2>
      <p className="muted">DNS Lens {status.appVersion}</p>
      <h3>Recent problems</h3>
      {status.recentProblems.length === 0 ? (
        <p className="muted">None since DNS Lens started.</p>
      ) : (
        <ul className="plain">
          {status.recentProblems.map((p) => {
            const l = stateLabel(p.state);
            return (
              <li key={p.at}>
                <span className="mono">{formatTime(p.at)}</span> <span className={`tone-${l.tone}`}>{l.word}</span>
                {"detail" in p.state && ` — ${p.state.detail}`}
              </li>
            );
          })}
        </ul>
      )}
      <h3>Rejected events</h3>
      {status.recentRejections.length === 0 ? (
        <p className="muted">None since DNS Lens started.</p>
      ) : (
        <>
          <p className="muted">
            {status.rejected.toLocaleString()} {status.rejected === 1 ? "event" : "events"} from the Windows log could not be read and were skipped. Latest
            reasons:
          </p>
          <ul className="plain">
            {status.recentRejections.map((r, i) => (
              <li key={`${r.at}-${i}`}>
                <span className="mono">{formatTime(r.at)}</span> — {r.reason}
              </li>
            ))}
          </ul>
        </>
      )}
      <h3>Coverage gaps</h3>
      <p className="muted">Periods whose lookups Windows overwrote before DNS Lens could read them.</p>
      {error && <p className="tone-error">{error}</p>}
      {gaps?.length === 0 && <p className="muted">No gaps recorded.</p>}
      {gaps && gaps.length > 0 && (
        <ul className="plain">
          {gaps.map((g) => (
            <li key={`${g.start}-${g.end}`}>
              <span className="mono">
                {formatTime(g.start)} – {formatTime(g.end)}
              </span>{" "}
              · {g.reason}
            </li>
          ))}
        </ul>
      )}
      <p className="actions">
        <button onClick={load}>Refresh</button>
        <button onClick={() => void save()}>Save diagnostics…</button>
      </p>
      <p className="muted small">
        The diagnostics file holds the status, problems, rejection reasons and gap times shown here. It contains no DNS records, domain or app names.
      </p>
      {saved && <p role="status">{saved}</p>}
    </div>
  );
}
