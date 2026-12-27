import { useEffect } from "react";
import type { Theme } from "@/bindings";

const dark = matchMedia("(prefers-color-scheme: dark)");

/** Resolves the Theme setting onto <html data-theme="light|dark">, following the OS while it's "system". */
export function useApplyTheme(theme: Theme | undefined) {
  useEffect(() => {
    if (!theme) return;
    const apply = () => {
      const resolved = theme === "system" ? (dark.matches ? "dark" : "light") : theme;
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    if (theme !== "system") return;
    dark.addEventListener("change", apply);
    return () => dark.removeEventListener("change", apply);
  }, [theme]);
}
