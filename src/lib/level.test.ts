import { describe, expect, it } from "vitest";
import type { Settings_Serialize as Settings } from "@/bindings";
import { languageNeedingLevel } from "./level";

const settings = (activeLanguage: Settings["activeLanguage"], zh: string | null, nl: string | null): Settings => ({
  activeLanguage,
  theme: "system",
  languages: [
    { language: "zh", level: zh, pinyin: true },
    { language: "nl", level: nl, pinyin: true },
  ],
});

describe("languageNeedingLevel", () => {
  it("asks for the Level the first time a language is opened", () => {
    expect(languageNeedingLevel(settings("zh", null, null))).toBe("zh");
  });

  it("doesn't ask again once the active language has a Level", () => {
    expect(languageNeedingLevel(settings("zh", "HSK 3.0 band 2", null))).toBeNull();
  });

  it("asks when switching to a language that hasn't been opened yet", () => {
    expect(languageNeedingLevel(settings("nl", "HSK 3.0 band 2", null))).toBe("nl");
  });
});
