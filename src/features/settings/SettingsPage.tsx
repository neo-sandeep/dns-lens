import { useCallback, useEffect, useState } from "react";
import { ConfirmDialog } from "../../components/ConfirmDialog";
import {
  backgroundSettings,
  compactDatabase,
  dataSettings,
  deleteHistory,
  errorMessage,
  exportEvents,
  importCancel,
  importChoose,
  importCommit,
  onHistoryChanged,
  setBackground,
  setRetention,
} from "../../lib/api";
import { formatBytes, formatTime, queryTypeName } from "../../lib/format";
import { getThemeChoice, setThemeChoice, THEME_CHOICES, type ThemeChoice } from "../../lib/theme";
import type { BackgroundSettings, DataSettings, DeleteScope, FileFormat, ImportPreview } from "../../types";

export const RETENTION_CHOICES = [7, 30, 90, 365, 0] as const;
export const retentionLabel = (d: number) => (d === 0 ? "Keep everything" : d === 365 ? "1 year" : `${d} days`);

type Confirm = { title: string; body: string; label: string; run: () => Promise<string> } | null;
type Msg = { tone: "ok" | "error"; text: string } | null;

export function SettingsPage() {
  const [data, setData] = useState<DataSettings | null>(null);
  const [error, setError] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [confirm, setConfirm] = useState<Confirm>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<Msg>(null);
  const [olderThan, setOlderThan] = useState(30);

  const load = useCallback(() => {
    dataSettings().then(
      (d) => {
        setData(d);
        setError("");
      },
      (e) => setError(errorMessage(e)),
    );
  }, []);
  useEffect(load, [load]);
  useEffect(() => {
    const unlisten = onHistoryChanged(load);
    return () => void unlisten.then((f) => f());
  }, [load]);

  /** Runs an action with a busy state and reports its outcome in one place. */
  const act = async (f: () => Promise<string | null>) => {
    setBusy(true);
    setMsg(null);
    try {
      const text = await f();
      if (text) setMsg({ tone: "ok", text });
    } catch (e) {
      setMsg({ tone: "error", text: errorMessage(e) });
    } finally {
      setBusy(false);
      load();
    }
  };

  const records = (n: number) => `${n.toLocaleString()} ${n === 1 ? "record" : "records"}`;

  const chooseImport = () =>
    act(async () => {
      setPreview(await importChoose());
      return null;
    });
  const commitImport = () =>
    act(async () => {
      const r = await importCommit();
      setPreview(null);
      return `Imported ${records(r.imported)}. They appear in History under the source "Imported files".`;
    });
  const cancelImport = () => {
    setPreview(null);
    void importCancel();
  };
  const exportAll = (format: FileFormat) =>
    act(async () => {
      const r = await exportEvents(format, null);
      return r ? `Saved ${records(r.rows)} to ${r.file}.` : null;
    });

  const ask = (title: string, body: string, label: string, run: () => Promise<string>) => setConfirm({ title, body, label, run });
  const remove = (scope: DeleteScope) => deleteHistory(scope).then((n) => `Deleted ${records(n)}.`);

  const changeRetention = (days: number) => {
    if (!data) return;
    const save = () => setRetention(days).then((n) => `Retention set to ${retentionLabel(days)}.${n > 0 ? ` Deleted ${records(n)}.` : ""}`);
    // Shortening retention deletes stored records now, so it needs the same confirmation as Delete.
    const shorter = days !== 0 && (data.retentionDays === 0 || days < data.retentionDays);
    if (shorter)
      ask(
        `Keep only the last ${retentionLabel(days)}?`,
        `Records older than ${retentionLabel(days)} are deleted now, and from then on automatically every hour while DNS Lens is running. This cannot be undone.`,
        "Delete older records",
        save,
      );
    else void act(save);
  };

  return (
    <section aria-labelledby="settings-title">
      <header className="page-header">
        <span className="label">06</span>
        <h1 id="settings-title">Settings</h1>
      </header>

      {error && (
        <div className="notice is-error" role="alert">
          <h2>Settings could not be loaded</h2>
          <p>{error}</p>
          <button onClick={load}>Retry</button>
        </div>
      )}
      {!data && !error && <p className="empty">Loading settings…</p>}

      {msg && (
        <p className={`tone-${msg.tone} settings-msg`} role={msg.tone === "error" ? "alert" : "status"}>
          {msg.text}
        </p>
      )}

      <BackgroundPanel />

      {data && (
        <>
          <div className="panel">
            <h2 className="label">Storage</h2>
            <p>
              DNS history is stored only on this computer, in <span className="mono">{data.databasePath}</span> (
              {data.databaseBytes === null ? "size unknown" : formatBytes(data.databaseBytes)}). Nothing is uploaded.
            </p>
            <label>
              <span className="label">Keep history for</span>{" "}
              <select value={data.retentionDays} disabled={busy} onChange={(e) => changeRetention(Number(e.target.value))}>
                {RETENTION_CHOICES.map((d) => (
                  <option key={d} value={d}>
                    {retentionLabel(d)}
                  </option>
                ))}
              </select>
            </label>
            <p className="muted small">
              Older records are deleted automatically every hour while DNS Lens is running.
              {data.retentionDays === 0 && " Automatic deletion is off; the database grows until you delete records."}
            </p>
          </div>

          <div className="panel">
            <h2 className="label">Import</h2>
            <p>
              Import records in DNS Lens Format v1: a CSV file with a header row, or a JSON array. Required: <span className="mono">timestamp</span>{" "}
              (RFC 3339 with a time zone, e.g. 2026-11-29T14:02:11Z) and <span className="mono">domain</span>. Optional:{" "}
              <span className="mono">query_type</span>, <span className="mono">response_status</span>, <span className="mono">answers</span>.
              Up to 100 MB and 1,000,000 rows. You see a preview before anything is stored.
            </p>
            {!preview && (
              <button onClick={() => void chooseImport()} disabled={busy}>
                Choose file…
              </button>
            )}
            {preview && <ImportPreviewPanel p={preview} busy={busy} onImport={() => void commitImport()} onCancel={cancelImport} />}
            {data.imports.length > 0 && (
              <>
                <h3>Imported files</h3>
                <ul className="plain imports">
                  {data.imports.map((b) => (
                    <li key={b.id}>
                      <span className="mono">{b.filename}</span> · {formatTime(b.importedAt)} · {records(b.remaining)} stored
                      {b.rejected > 0 && ` · ${b.rejected.toLocaleString()} rejected`}{" "}
                      <button
                        disabled={busy}
                        onClick={() =>
                          ask(`Delete records imported from ${b.filename}?`, `${records(b.remaining)} will be deleted. Collected records are not affected.`, "Delete", () =>
                            remove({ kind: "import", id: b.id }),
                          )
                        }
                      >
                        Delete…
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </div>

          <div className="panel">
            <h2 className="label">Export</h2>
            <p>
              Save every stored record as a file. To export only some records, filter them in History and use Export there. CSV exports
              protect against spreadsheet formulas.
            </p>
            <div className="actions">
              <button onClick={() => void exportAll("csv")} disabled={busy}>
                Export all as CSV…
              </button>
              <button onClick={() => void exportAll("json")} disabled={busy}>
                Export all as JSON…
              </button>
            </div>
          </div>

          <div className="panel">
            <h2 className="label">Delete history</h2>
            <div className="actions">
              <label>
                Older than{" "}
                <select value={olderThan} onChange={(e) => setOlderThan(Number(e.target.value))}>
                  {[1, 7, 30, 90].map((d) => (
                    <option key={d} value={d}>
                      {d === 1 ? "1 day" : `${d} days`}
                    </option>
                  ))}
                </select>
              </label>
              <button
                disabled={busy}
                onClick={() =>
                  ask(`Delete records older than ${olderThan === 1 ? "1 day" : `${olderThan} days`}?`, "This cannot be undone.", "Delete", () =>
                    remove({ kind: "older_than", days: olderThan }),
                  )
                }
              >
                Delete…
              </button>
              <button
                className="danger"
                disabled={busy}
                onClick={() =>
                  ask(
                    "Delete all stored history?",
                    "Every stored record, coverage gap and import is deleted. This cannot be undone. DNS Lens keeps collecting new lookups, and does not re-read ones it already stored from the Windows log.",
                    "Delete everything",
                    () => remove({ kind: "all" }),
                  )
                }
              >
                Delete all history…
              </button>
            </div>
            <p className="muted small">
              Deleted records are removed from the database; the file keeps its size until you compact it.{" "}
              <button
                disabled={busy}
                onClick={() =>
                  void act(async () => {
                    await compactDatabase();
                    return "Database compacted.";
                  })
                }
              >
                Compact database
              </button>
            </p>
          </div>

          <div className="panel">
            <h2 className="label">Appearance</h2>
            <ThemeSelect />
          </div>
        </>
      )}

      {confirm && (
        <ConfirmDialog
          title={confirm.title}
          body={confirm.body}
          confirmLabel={confirm.label}
          onCancel={() => setConfirm(null)}
          onConfirm={() => {
            const run = confirm.run;
            setConfirm(null);
            void act(run);
          }}
        />
      )}
    </section>
  );
}

function ThemeSelect() {
  const [choice, setChoice] = useState<ThemeChoice>(getThemeChoice);
  return (
    <label>
      <span className="label">Theme</span>{" "}
      <select
        value={choice}
        onChange={(e) => {
          const c = e.target.value as ThemeChoice;
          setThemeChoice(c);
          setChoice(c);
        }}
      >
        {(Object.keys(THEME_CHOICES) as ThemeChoice[]).map((c) => (
          <option key={c} value={c}>
            {THEME_CHOICES[c]}
          </option>
        ))}
      </select>
    </label>
  );
}

/** Tray mode and start at login (Q12). Both off by default; start at login needs tray mode. */
export function BackgroundPanel() {
  const [s, setS] = useState<BackgroundSettings | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    backgroundSettings().then(setS, (e) => setError(errorMessage(e)));
  }, []);

  const save = async (next: BackgroundSettings) => {
    setBusy(true);
    setError("");
    try {
      setS(await setBackground(next));
    } catch (e) {
      setError(errorMessage(e));
      backgroundSettings().then(setS, () => {}); // show what was actually saved
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="panel">
      <h2 className="label">Background collection</h2>
      <p>
        DNS Lens records lookups only while it is running. Windows keeps about a day of lookups, so anything older is lost while DNS Lens is
        closed.
      </p>
      {error && (
        <p className="tone-error" role="alert">
          {error}
        </p>
      )}
      {!s && !error && <p className="muted">Loading…</p>}
      {s && (
        <>
          <p>
            <label>
              <input
                type="checkbox"
                checked={s.trayMode}
                disabled={busy}
                // Turning tray mode off also turns start at login off: a hidden start would be unreachable.
                onChange={(e) => void save({ trayMode: e.target.checked, startAtLogin: e.target.checked && s.startAtLogin })}
              />{" "}
              Keep running in the tray when the window is closed
            </label>
          </p>
          <p>
            <label>
              <input
                type="checkbox"
                checked={s.startAtLogin}
                disabled={busy || !s.trayMode}
                onChange={(e) => void save({ trayMode: s.trayMode, startAtLogin: e.target.checked })}
              />{" "}
              Start DNS Lens hidden in the tray when I sign in to Windows
            </label>
          </p>
          <p className="muted small">
            {s.trayMode
              ? "To stop DNS Lens completely, right-click its tray icon and choose Quit DNS Lens."
              : "Closing the window quits DNS Lens. Start at login needs tray mode."}
          </p>
        </>
      )}
    </div>
  );
}

export function ImportPreviewPanel({ p, busy, onImport, onCancel }: { p: ImportPreview; busy: boolean; onImport: () => void; onCancel: () => void }) {
  return (
    <div className="import-preview" aria-label="Import preview">
      <dl className="spec">
        <div className="spec-row">
          <dt className="label">File</dt>
          <dd className="mono">
            {p.file} ({p.format.toUpperCase()})
          </dd>
        </div>
        <div className="spec-row">
          <dt className="label">Rows</dt>
          <dd>
            {p.total.toLocaleString()} read · <span className="tone-ok">{p.accepted.toLocaleString()} valid</span> ·{" "}
            <span className={p.rejected > 0 ? "tone-error" : undefined}>{p.rejected.toLocaleString()} rejected</span>
          </dd>
        </div>
        {p.first !== null && p.last !== null && (
          <div className="spec-row">
            <dt className="label">Time span</dt>
            <dd>
              {formatTime(p.first)} – {formatTime(p.last)}
            </dd>
          </div>
        )}
        {p.unknownFields.length > 0 && (
          <div className="spec-row">
            <dt className="label">Ignored columns</dt>
            <dd className="mono">{p.unknownFields.join(", ")}</dd>
          </div>
        )}
      </dl>
      {p.sample.length > 0 && (
        <>
          <h3>First rows</h3>
          <ul className="plain">
            {p.sample.map((s, i) => (
              <li key={i}>
                <span className="mono">{formatTime(s.timestamp)}</span> <span className="mono">{s.domain}</span>{" "}
                <span className="muted">{queryTypeName(s.queryType)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
      {p.rejections.length > 0 && (
        <>
          <h3>Rejected rows{p.rejected > p.rejections.length && ` (first ${p.rejections.length} of ${p.rejected.toLocaleString()})`}</h3>
          <ul className="plain">
            {p.rejections.map((r) => (
              <li key={r.row}>
                Row {r.row}: {r.reason}
              </li>
            ))}
          </ul>
        </>
      )}
      <div className="actions">
        <button onClick={onImport} disabled={busy || p.accepted === 0}>
          {p.accepted === 0 ? "Nothing to import" : `Import ${p.accepted.toLocaleString()} valid rows`}
        </button>
        <button onClick={onCancel} disabled={busy}>
          Cancel
        </button>
      </div>
      <p className="muted small">Imported records are labelled "Imported files". Importing the same file twice stores its rows twice.</p>
    </div>
  );
}
