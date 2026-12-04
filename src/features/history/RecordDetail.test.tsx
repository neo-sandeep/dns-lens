import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { DetailFields } from "./RecordDetail";
import type { EventDetail } from "../../types";

const base: EventDetail = {
  id: 42,
  observedAt: Date.UTC(2026, 10, 28, 12, 0, 0),
  domain: "www.example.com",
  queryType: 28,
  statusCode: 0,
  answers: "::1;",
  app: "chrome.exe",
  sourceId: 1,
  site: "example.com",
  domainOriginal: "WWW.Example.com.",
  sourceRecordId: 1234,
  sourceName: "Windows DNS Client log",
  sourceKind: "windows_dns_client",
  importFile: null,
};

const value = (label: string) => screen.getByText(label).nextElementSibling?.textContent;

afterEach(cleanup);

describe("DetailFields", () => {
  it("shows every stored field with its provenance", () => {
    render(<DetailFields d={base} />);
    expect(value("Time (UTC)")).toBe("2026-11-28T12:00:00.000Z");
    expect(value("As reported")).toBe("WWW.Example.com.");
    expect(value("Query type")).toBe("AAAA (28)");
    expect(value("Status")).toBe("OK");
    expect(value("Source record ID")).toBe("1234");
    expect(screen.getAllByText("SRC").length).toBeGreaterThan(0);
    expect(screen.getAllByText("APP").length).toBe(3); // site, domain (normalized) and source name
    expect(value("Site")).toBe("example.com");
  });

  it("names missing fields instead of leaving them blank", () => {
    render(<DetailFields d={{ ...base, answers: null, app: null, queryType: null, domainOriginal: null, sourceRecordId: null }} />);
    expect(value("Answers")).toBe("Not provided by source");
    expect(value("Query type")).toBe("Not provided by source");
    expect(value("Requesting app (from Windows)")).toBe("Not identified by Windows");
    expect(value("As reported")).toBe("Same as domain");
  });
});
