/** FR-082 theme choice. A display preference only, so it lives in localStorage, not the history database. */
export type ThemeChoice = "system" | "light" | "dark";
export const THEME_CHOICES: Record<ThemeChoice, string> = { system: "Same as Windows", light: "Light", dark: "Dark" };

const KEY = "dns-lens-theme";
const DARK_QUERY = "(prefers-color-scheme: dark)";

export function getThemeChoice(): ThemeChoice {
  const v = localStorage.getItem(KEY);
  return v === "light" || v === "dark" ? v : "system";
}

export function resolveTheme(choice: ThemeChoice, systemDark: boolean): "light" | "dark" {
  return choice === "system" ? (systemDark ? "dark" : "light") : choice;
}

function apply() {
  const systemDark = window.matchMedia?.(DARK_QUERY).matches ?? false;
  document.documentElement.dataset.theme = resolveTheme(getThemeChoice(), systemDark);
}

export function setThemeChoice(choice: ThemeChoice) {
  localStorage.setItem(KEY, choice);
  apply();
}

/** Call once at startup: applies the saved choice and follows Windows while it is "system". */
export function initTheme() {
  apply();
  window.matchMedia?.(DARK_QUERY).addEventListener("change", apply);
}
