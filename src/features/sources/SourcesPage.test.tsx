import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { Diagnostics, LoggingSetup } from "./SourcesPage";
import type { SourceStatus } from "../../types";

vi.mock("../../lib/api", () => ({
  enableDnsLog: vi.fn(),
  errorCode: vi.fn(),
  errorMessage: String,
  listGaps: vi.fn(() => Promise.resolve([])),
  exportDiagnostics: vi.fn(),
}));

const base: SourceStatus = {
  sourceName: "Windows DNS Client log",
  state: { state: "running" },
  lastEventAt: null,
  eventsStored: 0,
  rejected: 0,
  logMaxBytes: 1_052_672,
  retryInSecs: null,
  coverage: "",
  recentProblems: [],
  recentRejections: [],
  appVersion: "0.1.0",
};

afterEach(cleanup);

describe("LoggingSetup", () => {
  it("offers to turn logging on, with the 32 MB option unchecked", () => {
    render(<LoggingSetup status={{ ...base, state: { state: "setup_required", detail: "off" } }} />);
    expect(screen.getByRole("button", { name: "Turn on logging…" })).toBeTruthy();
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText("wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:true")).toBeTruthy();
  });

  it("offers 32 MB only while the log is smaller", () => {
    render(<LoggingSetup status={base} />);
    expect(screen.getByRole("button", { name: "Increase log to 32 MB…" })).toBeTruthy();
    cleanup();
    const { container } = render(<LoggingSetup status={{ ...base, logMaxBytes: 32 * 1024 * 1024 }} />);
    expect(container.textContent).toBe("");
  });
});

describe("Diagnostics", () => {
  it("shows the version and why events were rejected (FR-022)", () => {
    const status = { ...base, rejected: 3, recentRejections: [{ at: 0, reason: "invalid QueryName: empty domain" }] };
    render(<Diagnostics status={status} />);
    expect(screen.getByText("DNS Lens 0.1.0")).toBeTruthy();
    expect(screen.getByText(/3 events from the Windows log could not be read/)).toBeTruthy();
    expect(screen.getByText(/invalid QueryName: empty domain/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Save diagnostics…" })).toBeTruthy();
  });
});
