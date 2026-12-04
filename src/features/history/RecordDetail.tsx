import { useEffect, useRef, useState } from "react";
import { errorMessage, getEvent } from "../../lib/api";
import { eventLabel } from "../../lib/history";
import { queryTypeName, statusText } from "../../lib/format";
import type { EventDetail } from "../../types";

const NOT_PROVIDED = "Not provided by source";

type Field = { label: string; value: string | null; from: "source" | "DNS Lens"; mono?: boolean; missing?: string };

/** Spec-sheet record detail (FR-044/045): every stored field, where it came from, and what is missing. */
export function DetailFields({ d }: { d: EventDetail }) {
  const at = new Date(d.observedAt);
  const fields: Field[] = [
    { label: "Time (local)", value: at.toLocaleString(undefined, { hour12: false }), from: "source" },
    { label: "Time (UTC)", value: at.toISOString(), from: "source", mono: true },
    { label: "Site", value: d.site, from: "DNS Lens", mono: true, missing: "None (single-label name)" },
    { label: "Domain", value: d.domain, from: "DNS Lens", mono: true },
    // Only stored when normalization changed the name (trailing dot, case).
    { label: "As reported", value: d.domainOriginal, from: "source", mono: true, missing: "Same as domain" },
    { label: "Query type", value: d.queryType === null ? null : `${queryTypeName(d.queryType)} (${d.queryType})`, from: "source", mono: true },
    { label: "Status", value: d.statusCode === null ? null : statusText(d.statusCode).text, from: "source" },
    { label: "Answers", value: d.answers, from: "source", mono: true },
    { label: "Requesting app (from Windows)", value: d.app, from: "source", mono: true, missing: "Not identified by Windows" },
    { label: "Source", value: d.sourceName, from: "DNS Lens" },
    ...(d.importFile ? [{ label: "Imported from file", value: d.importFile, from: "DNS Lens" as const, mono: true }] : []),
    { label: "Source record ID", value: d.sourceRecordId === null ? null : String(d.sourceRecordId), from: "source", mono: true },
  ];
  return (
    <dl className="spec">
      {fields.map((f) => (
        <div key={f.label} className="spec-row">
          <dt className="label">{f.label}</dt>
          <dd className={f.value === null ? "muted" : f.mono ? "mono" : undefined}>{f.value ?? f.missing ?? NOT_PROVIDED}</dd>
          <dd className="prov" title={f.from === "source" ? "Value read from the DNS source" : "Value derived by DNS Lens"}>
            {f.from === "source" ? "SRC" : "APP"}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export function RecordDetail({ id, onClose }: { id: number; onClose: () => void }) {
  const [detail, setDetail] = useState<EventDetail | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    let live = true;
    setDetail(null);
    setError("");
    getEvent(id)
      .then((d) => live && setDetail(d))
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [id]);

  // The panel comes after up to 2,000 rows in tab order: move focus to it on open and on each new
  // record, and hand focus back to the row that opened it when it closes.
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    return () => {
      if (opener?.isConnected) opener.focus();
    };
  }, []);
  useEffect(() => {
    heading.current?.focus();
  }, [id]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <aside className="detail" aria-labelledby="detail-title">
      <header className="detail-header">
        <h2 id="detail-title" className="label" tabIndex={-1} ref={heading}>
          Record detail · <span className="accent">{eventLabel(id)}</span>
        </h2>
        <button onClick={onClose} aria-label="Close record detail">
          Close
        </button>
      </header>
      {error && (
        <p className="notice is-error" role="alert">
          {error}
        </p>
      )}
      {!error && !detail && <p className="muted">Loading record…</p>}
      {detail && <DetailFields d={detail} />}
      <p className="detail-note">
        SRC = read from the DNS source · APP = derived by DNS Lens. A DNS lookup shows that a name was looked up, not the full web address or page content.
      </p>
    </aside>
  );
}
