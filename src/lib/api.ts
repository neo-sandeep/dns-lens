import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BackgroundSettings,
  BrowserCoverage,
  DataSettings,
  DeleteScope,
  FileFormat,
  ImportPreview,
  Cursor,
  DnsEvent,
  EventDetail,
  EventPage,
  FilterOptions,
  HistoryFilter,
  Overview,
  OverviewRange,
  SourceStatus,
  StoredGap,
} from "../types";

export const getStatus = () => invoke<SourceStatus>("get_status");

export const listEvents = (filter: HistoryFilter, after: Cursor | null, limit = 100) =>
  invoke<EventPage>("list_events", { filter, after, limit });

export const getEvent = (id: number) => invoke<EventDetail>("get_event", { id });

export const filterOptions = () => invoke<FilterOptions>("filter_options");

export const overview = (range: OverviewRange, browsersOnly: boolean) =>
  invoke<Overview>("overview", { range, browsersOnly, tzOffsetMinutes: -new Date().getTimezoneOffset() });

/** Stops or restarts reading the Windows log (Live page). */
export const setCollecting = (on: boolean) => invoke<void>("set_collecting", { on });

/** Opens the system file picker and validates the file; nothing is stored yet. Null = cancelled. */
export const importChoose = () => invoke<ImportPreview | null>("import_choose");
export const importCommit = () => invoke<{ batchId: number; imported: number }>("import_commit");
export const importCancel = () => invoke<void>("import_cancel");

/** Opens the system save dialog. `filter` null = every stored record. Null result = cancelled. */
export const exportEvents = (format: FileFormat, filter: HistoryFilter | null) =>
  invoke<{ file: string; rows: number } | null>("export_events", { format, filter });

export const backgroundSettings = () => invoke<BackgroundSettings>("background_settings");
/** Start at login requires tray mode; the backend refuses the other combination. */
export const setBackground = (s: BackgroundSettings) => invoke<BackgroundSettings>("set_background", { ...s });

export const dataSettings = () => invoke<DataSettings>("data_settings");
export const setRetention = (days: number) => invoke<number>("set_retention", { days });
export const deleteHistory = (scope: DeleteScope) => invoke<number>("delete_history", { scope });
export const compactDatabase = () => invoke<void>("compact_database");

/** Stored rows changed (import, deletion, retention): pages should reload. */
export const onHistoryChanged = (cb: () => void): Promise<UnlistenFn> => listen("history-changed", () => cb());

export const listGaps = () => invoke<StoredGap[]>("list_gaps");

/** Opens a save dialog; resolves to the saved file name, or null if the user cancelled. */
export const exportDiagnostics = () => invoke<string | null>("export_diagnostics");

/** Shows the Windows administrator prompt; rejects with code "declined" if the user says no. */
export const enableDnsLog = (increaseSize: boolean) => invoke<void>("enable_dns_log", { increaseSize });

export const browserCoverage = () => invoke<BrowserCoverage[]>("browser_coverage");

export const setBrowserCoverage = (on: boolean) => invoke<BrowserCoverage[]>("set_browser_coverage", { on });

export const onStatus = (cb: (s: SourceStatus) => void): Promise<UnlistenFn> =>
  listen<SourceStatus>("source-status", (e) => cb(e.payload));

export const onEvents = (cb: (rows: DnsEvent[]) => void): Promise<UnlistenFn> =>
  listen<DnsEvent[]>("dns-events", (e) => cb(e.payload));

/** Tauri command errors arrive as { code, message }. */
export const errorCode = (e: unknown): string | null =>
  e && typeof e === "object" && "code" in e ? String((e as { code: unknown }).code) : null;

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}
