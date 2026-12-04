import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { BackgroundSettings, DataSettings, ImportPreview } from "../../types";

const setRetention = vi.fn(async (_d: number) => 0);
let settings: DataSettings = { retentionDays: 30, databaseBytes: 1_048_576, databasePath: "C:\fixture\dns-lens.sqlite3", imports: [] };
const setBackground = vi.fn(async (s: BackgroundSettings) => s);
let background: BackgroundSettings = { trayMode: false, startAtLogin: false };
vi.mock("../../lib/api", () => ({
  backgroundSettings: async () => background,
  setBackground: (s: BackgroundSettings) => setBackground(s),
  dataSettings: async () => settings,
  setRetention: (d: number) => setRetention(d),
  onHistoryChanged: () => Promise.resolve(() => {}),
  errorMessage: String,
  compactDatabase: vi.fn(),
  deleteHistory: vi.fn(),
  exportEvents: vi.fn(),
  importCancel: vi.fn(),
  importChoose: vi.fn(),
  importCommit: vi.fn(),
}));
// jsdom has no showModal; WebView2 (the app runtime) does.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
const { SettingsPage, ImportPreviewPanel, BackgroundPanel } = await import("./SettingsPage");

afterEach(() => {
  cleanup();
  setRetention.mockClear();
  setBackground.mockClear();
});

describe("BackgroundPanel", () => {
  const tray = () => screen.findByRole("checkbox", { name: /Keep running in the tray/ });
  const login = () => screen.findByRole("checkbox", { name: /Start DNS Lens hidden/ });

  it("keeps start at login unavailable until tray mode is on", async () => {
    background = { trayMode: false, startAtLogin: false };
    render(<BackgroundPanel />);
    expect(((await login()) as HTMLInputElement).disabled).toBe(true);
    fireEvent.click(await tray());
    await waitFor(() => expect(setBackground).toHaveBeenCalledWith({ trayMode: true, startAtLogin: false }));
    await waitFor(async () => expect(((await login()) as HTMLInputElement).disabled).toBe(false));
  });

  it("turns start at login off together with tray mode", async () => {
    background = { trayMode: true, startAtLogin: true };
    render(<BackgroundPanel />);
    fireEvent.click(await tray());
    await waitFor(() => expect(setBackground).toHaveBeenCalledWith({ trayMode: false, startAtLogin: false }));
  });
});

const retentionSelect = () => screen.findByRole("combobox", { name: /Keep history for/ });

describe("SettingsPage retention", () => {
  it("asks before shortening retention, because that deletes records", async () => {
    render(<SettingsPage />);
    fireEvent.change(await retentionSelect(), { target: { value: "7" } });
    expect(screen.getByText("Keep only the last 7 days?")).toBeTruthy();
    expect(setRetention).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(setRetention).not.toHaveBeenCalled();
  });

  it("saves longer retention or keep-everything without asking", async () => {
    render(<SettingsPage />);
    fireEvent.change(await retentionSelect(), { target: { value: "0" } });
    await waitFor(() => expect(setRetention).toHaveBeenCalledWith(0));
    expect(screen.queryByText(/Keep only the last/)).toBeNull();
  });
});

describe("ImportPreviewPanel", () => {
  const p: ImportPreview = {
    file: "fixture.csv", format: "csv", total: 3, accepted: 0, rejected: 3,
    rejections: [{ row: 1, reason: "timestamp is missing" }], unknownFields: ["extra"],
    first: null, last: null, sample: [],
  };
  it("shows rejection reasons and refuses to import a file with no valid rows", () => {
    render(<ImportPreviewPanel p={p} busy={false} onImport={() => {}} onCancel={() => {}} />);
    expect(screen.getByText("Row 1: timestamp is missing")).toBeTruthy();
    expect(screen.getByText("extra")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Nothing to import" }) as HTMLButtonElement).disabled).toBe(true);
  });
});
