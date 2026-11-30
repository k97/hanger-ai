import { getCurrentWindow } from "@tauri-apps/api/window";

/** The saved appearance, cached where the page can read it before React renders. The store is the
 *  source of truth (`theme`, read by App through IPC); this is its last-known copy, rewritten whenever
 *  App reads or changes it, so it can be stale for one launch at most. */
export const THEME_CACHE_KEY = "hanger.theme";

type Pref = "light" | "dark" | "auto";

export function rememberTheme(pref: Pref | null): void {
  try {
    if (pref === null) localStorage.removeItem(THEME_CACHE_KEY);
    else localStorage.setItem(THEME_CACHE_KEY, pref);
  } catch {
    // Storage blocked: the next launch falls back to the system, as it did before the cache.
  }
}

/** Applies the cached choice before first render. The window's ground is the native vibrancy
 *  material, which follows the NSWindow appearance, so `setTheme` has to go out as early as the
 *  page can send it: App's own effect waits behind a chain of preference reads, and until then a
 *  light choice on a dark system drew dark. With nothing cached it does nothing. */
export function bootTheme(): void {
  let pref: string | null = null;
  try {
    pref = localStorage.getItem(THEME_CACHE_KEY);
  } catch {
    return;
  }
  if (pref !== "light" && pref !== "dark" && pref !== "auto") return;
  const dark =
    pref === "auto"
      ? typeof window.matchMedia === "function" && window.matchMedia("(prefers-color-scheme: dark)").matches
      : pref === "dark";
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.dataset.appearance = dark ? "dark" : "light";
  if ("__TAURI_INTERNALS__" in window) getCurrentWindow().setTheme(dark ? "dark" : "light").catch(() => {});
}
