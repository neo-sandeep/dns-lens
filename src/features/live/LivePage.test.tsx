import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { DnsEvent, SourceStatus } from "../../types";

let push: (rows: DnsEvent[]) => void = () => {};
const setCollecting = vi.fn(async (_on: boolean) => {});
vi.mock("../../lib/api", () => ({
  onEvents: (cb: (rows: DnsEvent[]) => void) => {
    push = cb;
    return Promise.resolve(() => {});
  },
  setCollecting: (on: boolean) => setCollecting(on),
  errorMessage: String,
}));
const { LivePage } = await import("./LivePage");

// Test fixtures only — never used by the app.
const ev = (id: number): DnsEvent => ({
  id, observedAt: 1_000 + id, domain: `n${id}.fixture.example`, queryType: 1, statusCode: 0, answers: null, app: null, sourceId: 1, site: "fixture.example",
});
const running: SourceStatus = {
  sourceName: "Windows DNS Client log", state: { state: "running" }, lastEventAt: null, eventsStored: 0, rejected: 0,
  logMaxBytes: null, retryInSecs: null, coverage: "", recentProblems: [], recentRejections: [], appVersion: "0.1.0",
};

afterEach(cleanup);

describe("LivePage", () => {
  it("shows only real rows, and pausing holds new rows without stopping collection", () => {
    render(<LivePage status={running} />);
    expect(screen.getByText(/Waiting for new lookups/)).toBeTruthy();
    act(() => push([ev(1)]));
    expect(screen.getByText("n1.fixture.example")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Pause display" }));
    act(() => push([ev(2)]));
    expect(screen.queryByText("n2.fixture.example")).toBeNull();
    expect(screen.getByText(/1 new event stored since pausing/)).toBeTruthy();
    expect(setCollecting).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /Resume display/ }));
    expect(screen.getByText("n2.fixture.example")).toBeTruthy();
  });

  it("stop and start collection are a separate control", () => {
    render(<LivePage status={running} />);
    fireEvent.click(screen.getByRole("button", { name: "Stop collection" }));
    expect(setCollecting).toHaveBeenCalledWith(false);
    cleanup();
    render(<LivePage status={{ ...running, state: { state: "stopped" } }} />);
    fireEvent.click(screen.getByRole("button", { name: "Start collection" }));
    expect(setCollecting).toHaveBeenLastCalledWith(true);
  });
});
