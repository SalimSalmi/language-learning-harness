import { describe, expect, it } from "vitest";
import type { Settings_Serialize as Settings } from "@/bindings";
import { firstOpenPrompt } from "./level";

const settings = (activeLanguage: Settings["activeLanguage"], zh: string | null, nl: string | null): Settings => ({
  activeLanguage,
  theme: "system",
  languages: [
    { language: "zh", level: zh, pinyin: true },
    { language: "nl", level: nl, pinyin: true },
  ],
});

describe("firstOpenPrompt", () => {
  it("asks for a language, then its Level, on a fresh install", () => {
    expect(firstOpenPrompt(settings(null, null, null))).toEqual({ language: null });
  });

  it("doesn't ask once the active language has a Level", () => {
    expect(firstOpenPrompt(settings("zh", "HSK 3.0 band 2", null))).toBeNull();
  });

  it("asks only for the Level when switching to a language that hasn't been opened yet", () => {
    expect(firstOpenPrompt(settings("nl", "HSK 3.0 band 2", null))).toEqual({ language: "nl" });
  });
});
