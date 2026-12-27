import type { Language, Settings_Serialize as Settings } from "@/bindings";

/**
 * What the first-open prompt must ask, or `null` when nothing:
 * `{ language: null }` on a fresh install (pick a language, then its Level);
 * `{ language }` when the active language hasn't had its Level picked yet.
 */
export function firstOpenPrompt(s: Settings): { language: Language | null } | null {
  if (s.activeLanguage === null) return { language: null };
  const active = s.languages.find((l) => l.language === s.activeLanguage);
  return active?.level === null ? { language: s.activeLanguage } : null;
}
