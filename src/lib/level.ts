import type { Language, Settings_Serialize as Settings } from "@/bindings";

/** The active language, if the Learner hasn't picked its Level yet (its first open). */
export function languageNeedingLevel(s: Settings): Language | null {
  const active = s.languages.find((l) => l.language === s.activeLanguage);
  return active && active.level === null ? s.activeLanguage : null;
}
