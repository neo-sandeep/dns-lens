import { useState } from "react";
import type { SourceStatus } from "../../types";

// Mirrors ENABLE_COMMAND in src-tauri/src/sources/windows.rs.
export const ENABLE_COMMAND = "wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:true";

/** Explains, in plain language, why no new records are arriving and what the user can do. */
export function SourceNotice({ status }: { status: SourceStatus | null }) {
  const [copied, setCopied] = useState<"idle" | "done" | "failed">("idle");
  if (!status || !("detail" in status.state)) return null;
  const { state, detail } = status.state;

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(ENABLE_COMMAND);
      setCopied("done");
    } catch {
      setCopied("failed");
    }
    setTimeout(() => setCopied("idle"), 2500);
  };

  if (state === "setup_required") {
    return (
      <div className="notice" role="region" aria-label="Setup required">
        <h2>Windows DNS logging is turned off</h2>
        <p>{detail} DNS Lens never changes this on its own.</p>
        <p>
          <a href="#sources">Turn it on from the Sources page</a> (Windows asks for administrator approval), or open Terminal or
          PowerShell as administrator and run:
        </p>
        <div className="command">
          <code>{ENABLE_COMMAND}</code>
          <button onClick={() => void copy()}>{copied === "done" ? "Copied" : "Copy command"}</button>
        </div>
        {copied === "failed" && <p>Copying is not available here; select the command and copy it manually.</p>}
        <p>DNS Lens checks again automatically. Existing history is not affected.</p>
      </div>
    );
  }

  const titles: Record<typeof state, string> = {
    permission_required: "Permission required",
    unavailable: "DNS source unavailable",
    degraded: "New events may not be saved",
    error: "DNS source error",
  };
  return (
    <div className={`notice ${state === "degraded" ? "" : "is-error"}`} role="alert">
      <h2>{titles[state]}</h2>
      <p>{detail}</p>
      <p>No new records are being received until this is resolved. Existing history remains stored.</p>
    </div>
  );
}
