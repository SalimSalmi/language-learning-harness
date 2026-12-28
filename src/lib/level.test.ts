import { describe, expect, it } from "vitest";
import type { Settings_Serialize as Settings } from "@/bindings";
import { needsLevel } from "./level";

const settings = (zh: string | null, nl: string | null): Settings => ({
  activeLanguage: zh ? "zh" : null,
  theme: "system",
  languages: [
    { language: "zh", level: zh, pinyin: true, dailyGoal: 50, newCardLimit: 10 },
    { language: "nl", level: nl, pinyin: true, dailyGoal: 50, newCardLimit: 10 },
  ],
});

describe("needsLevel", () => {
  it("asks for the Level of a language that hasn't been opened yet", () => {
    expect(needsLevel(settings("HSK 3.0 band 2", null), "nl")).toBe(true);
  });

  it("switches straight to a language that already has a Level", () => {
    expect(needsLevel(settings("HSK 3.0 band 2", "CEFR B1"), "nl")).toBe(false);
  });
});
