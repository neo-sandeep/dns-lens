import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { StatusBar } from "./StatusBar";
import type { SourceStatus } from "../types";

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

describe("StatusBar", () => {
  it("shows 'waiting for events' when running but nothing has arrived", () => {
    render(<StatusBar status={base} error={null} />);
    expect(screen.getByRole("status").textContent).toBe("● RUNNING");
    expect(screen.getByText("waiting for events")).toBeTruthy();
  });

  it("never shows RUNNING for a source that needs setup", () => {
    render(<StatusBar status={{ ...base, state: { state: "setup_required", detail: "off" }, retryInSecs: 4 }} error={null} />);
    expect(screen.getByRole("status").textContent).toBe("▲ SETUP REQUIRED");
    expect(screen.queryByText(/RUNNING/)).toBeNull();
    expect(screen.getByText("checks again in 4 s")).toBeTruthy();
  });

  it("reports a status failure instead of a healthy state", () => {
    render(<StatusBar status={null} error="ipc down" />);
    expect(screen.getByRole("status").textContent).toContain("ERROR");
  });
});
