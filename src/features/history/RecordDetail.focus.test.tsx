import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";

vi.mock("../../lib/api", () => ({
  getEvent: () => new Promise(() => {}), // stays loading; focus does not depend on the data
  errorMessage: String,
}));
const { RecordDetail } = await import("./RecordDetail");

afterEach(cleanup);

describe("RecordDetail focus", () => {
  it("moves focus to the panel on open and back to the opener on close", () => {
    const row = document.createElement("button");
    document.body.append(row);
    row.focus();

    const { unmount } = render(<RecordDetail id={7} onClose={() => {}} />);
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: /Record detail/ }));

    unmount();
    expect(document.activeElement).toBe(row);
    row.remove();
  });
});
