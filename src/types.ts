// Mirrors src-tauri/src/sources/mod.rs and src-tauri/src/dns/mod.rs (serde camelCase).

export type SourceState =
  | { state: "checking" | "ready" | "running" | "stopped" }
  | {
      state: "permission_required" | "unavailable" | "degraded" | "error" | "setup_required";
      detail: string;
    };

export interface SourceStatus {
  sourceName: string;
  state: SourceState;
  lastEventAt: number | null;
  eventsStored: number;
  rejected: number;
  logMaxBytes: number | null;
  retryInSecs: number | null;
  coverage: string;
  /** Newest first: recent non-running states (Diagnostics). */
  recentProblems: { at: number; state: SourceState }[];
  /** Newest first; why recent source events were rejected (no domain names). */
  recentRejections: { at: number; reason: string }[];
  appVersion: string;
}

export interface DnsEvent {
  id: number;
  observedAt: number; // unix ms UTC
  domain: string;
  queryType: number | null;
  statusCode: number | null;
  answers: string | null;
  app: string | null;
  sourceId: number;
  /** Registrable domain (eTLD+1), e.g. reddit.com; null for single-label names such as wpad. */
  site: string | null;
}

export interface Cursor {
  observedAt: number;
  id: number;
}

export interface EventPage {
  events: DnsEvent[];
  next: Cursor | null;
}

/** Mirrors storage::Filter. Omitted fields mean "any". */
export interface HistoryFilter {
  search?: string;
  queryType?: number;
  outcome?: "ok" | "failed";
  app?: string;
  since?: number; // unix ms
  site?: string;
  sourceId?: number;
  oldestFirst?: boolean;
}

/** Mirrors storage::EventDetail. */
export interface EventDetail extends DnsEvent {
  domainOriginal: string | null;
  sourceRecordId: number | null;
  sourceName: string;
  sourceKind: string;
  importFile: string | null;
}

export interface FilterOptions {
  queryTypes: number[];
  apps: string[];
  sources: { id: number; name: string }[];
}

export type Coverage = "off" | "on" | "partial" | "managed_elsewhere";
export interface BrowserCoverage {
  browser: "Chrome" | "Edge";
  coverage: Coverage;
}

export interface StoredGap {
  start: number;
  end: number;
  reason: string;
}

/** Mirrors storage::stats (Overview). */
export interface SiteCount {
  site: string;
  lookups: number;
  names: number;
  lastSeen: number;
}
export interface Bucket {
  start: number;
  lookups: number;
}
export interface Overview {
  lookups: number;
  failed: number;
  uniqueDomains: number;
  uniqueSites: number;
  sites: SiteCount[];
  sitesTruncated: boolean;
  activity: Bucket[];
  bucketMs: number;
  queryTypes: Share<number | null>[];
  apps: Share<string | null>[];
}
export interface Share<K> {
  key: K;
  lookups: number;
}
export type OverviewRange = "24h" | "7d" | "30d" | "all";

/** Mirrors the import/export and data-settings commands. */
export type FileFormat = "csv" | "json";
export interface ImportPreview {
  file: string;
  format: FileFormat;
  total: number;
  accepted: number;
  rejected: number;
  rejections: { row: number; reason: string }[];
  unknownFields: string[];
  first: number | null;
  last: number | null;
  sample: { timestamp: number; domain: string; queryType: number | null }[];
}
export interface ImportBatch {
  id: number;
  filename: string;
  format: FileFormat;
  importedAt: number;
  accepted: number;
  rejected: number;
  remaining: number;
}
export interface BackgroundSettings {
  trayMode: boolean;
  startAtLogin: boolean;
}
export interface DataSettings {
  retentionDays: number;
  databaseBytes: number | null; // null = size could not be read
  databasePath: string;
  imports: ImportBatch[];
}
export type DeleteScope = { kind: "all" } | { kind: "older_than"; days: number } | { kind: "import"; id: number };
