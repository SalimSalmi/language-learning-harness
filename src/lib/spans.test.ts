import { describe, expect, it } from "vitest";
import { around, pieces } from "./spans";

describe("pieces", () => {
  it("keeps the text between spans as plain pieces", () => {
    const text = "Ik belde hem op.";
    const spans = [
      { start: 0, end: 2, lemmas: ["ik"] },
      { start: 3, end: 8, lemmas: ["opbellen", "bellen"] },
      { start: 13, end: 15, lemmas: [] },
    ];
    expect(pieces(text, spans)).toEqual([
      { text: "Ik", lemmas: ["ik"] },
      { text: " " },
      { text: "belde", lemmas: ["opbellen", "bellen"] },
      { text: " hem " },
      { text: "op" },
      { text: "." },
    ]);
  });

  it("slices by UTF-16 offsets", () => {
    expect(pieces("我在银行。", [{ start: 2, end: 4, lemmas: ["银行"] }])).toEqual([
      { text: "我在" },
      { text: "银行", lemmas: ["银行"] },
      { text: "。" },
    ]);
  });
});

describe("around", () => {
  it("splits a message around the Learner's mistake", () => {
    expect(around("不，我昨天来了这里吃饭过。", "我昨天来了这里吃饭过")).toEqual(["不，", "我昨天来了这里吃饭过", "。"]);
  });
  it("marks the whole message when the mistake isn't quoted exactly", () => {
    expect(around("Ik heb gegaan.", "ik ben gegaan")).toEqual(["", "Ik heb gegaan.", ""]);
    expect(around("Ik heb gegaan.", "")).toEqual(["", "Ik heb gegaan.", ""]);
  });
});
