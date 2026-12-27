import type { Language, Settings_Serialize as Settings } from "@/bindings";

/** Whether the Learner must pick `language`'s Level before switching to it (its first open). */
export function needsLevel(s: Settings, language: Language): boolean {
  return s.languages.find((l) => l.language === language)?.level == null;
}
