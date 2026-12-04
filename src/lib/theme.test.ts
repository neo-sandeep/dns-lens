import { afterEach, describe, expect, it } from "vitest";
import { getThemeChoice, resolveTheme, setThemeChoice } from "./theme";

afterEach(() => localStorage.clear());

describe("theme", () => {
  it("follows Windows only when the choice is system", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });

  it("saves the choice, applies it, and ignores unknown stored values", () => {
    expect(getThemeChoice()).toBe("system");
    setThemeChoice("dark");
    expect(getThemeChoice()).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
    localStorage.setItem("dns-lens-theme", "neon");
    expect(getThemeChoice()).toBe("system");
  });
});
