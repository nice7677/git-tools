import { describe, expect, it } from "vitest";
import { parseDiff3, resultText, withFileEnds } from "./diff3";

const merged = [
  "a\n",
  "<<<<<<< Yours\n", "OURS\n", "||||||| Base\n", "b\n", "=======\n", "THEIRS\n", ">>>>>>> Theirs\n",
  "c\n",
  "<<<<<<< Yours\n", "x\n", "||||||| Base\n", "=======\n", "y1\n", "y2\n", ">>>>>>> Theirs\n",
].join("");

describe("parseDiff3", () => {
  it("splits common text and conflicts", () => {
    const s = parseDiff3(merged);
    expect(s).toEqual([
      { kind: "common", text: "a\n" },
      { kind: "conflict", ours: "OURS\n", base: "b\n", theirs: "THEIRS\n" },
      { kind: "common", text: "c\n" },
      { kind: "conflict", ours: "x\n", base: "", theirs: "y1\ny2\n" },
    ]);
  });

  it("treats marker-like lines outside a conflict as text", () => {
    const s = parseDiff3("=======\n>>>>>>> Theirs\n<<<<<<< Mine\n");
    expect(s).toEqual([{ kind: "common", text: "=======\n>>>>>>> Theirs\n<<<<<<< Mine\n" }]);
  });

  it("keeps an unterminated conflict as text", () => {
    const t = "a\n<<<<<<< Yours\nours\n";
    expect(parseDiff3(t)).toEqual([{ kind: "common", text: t }]);
  });

  it("handles CRLF markers and no trailing newline", () => {
    const s = parseDiff3("<<<<<<< Yours\r\no\r\n||||||| Base\r\n=======\r\nt\r\n>>>>>>> Theirs");
    expect(s).toEqual([{ kind: "conflict", ours: "o\r\n", base: "", theirs: "t\r\n" }]);
  });
});

describe("resultText", () => {
  it("fills unresolved conflicts with base and reports line ranges", () => {
    const r = resultText(parseDiff3(merged), [null, null]);
    expect(r.text).toBe("a\nb\nc\n");
    expect(r.ranges).toEqual([{ start: 2, end: 2 }, { start: 4, end: 3 }]);
  });

  it("applies choices", () => {
    const segs = parseDiff3(merged);
    expect(resultText(segs, ["ours", "theirs"]).text).toBe("a\nOURS\nc\ny1\ny2\n");
    const both = resultText(segs, ["both", "ours"]);
    expect(both.text).toBe("a\nOURS\nTHEIRS\nc\nx\n");
    expect(both.ranges).toEqual([{ start: 2, end: 3 }, { start: 5, end: 5 }]);
    // character offsets, used to place editor decorations (end exclusive)
    expect(both.offsets).toEqual([{ from: 2, to: 14 }, { from: 16, to: 18 }]);
    expect(resultText(segs, [null, null]).offsets).toEqual([{ from: 2, to: 4 }, { from: 6, to: 6 }]);
  });
});

it("a file without a line ending at its end gets none", () => {
  const segs = parseDiff3("a\r\n<<<<<<< Yours\r\no\r\n||||||| Base\r\nb\r\n=======\r\nt\r\n>>>>>>> Theirs\r\n");
  const result = (files: { ours: string; base: string; theirs: string }) =>
    ([null, "ours", "theirs", "both"] as const).map((c) => resultText(withFileEnds(segs, files), [c]).text);
  expect(result({ ours: "a\r\no", base: "a\r\nb", theirs: "a\r\nt" })).toEqual(["a\r\nb", "a\r\no", "a\r\nt", "a\r\no\r\nt"]);
  expect(result({ ours: "a\r\no", base: "a\r\nb\r\n", theirs: "a\r\nt\r\n" })).toEqual(["a\r\nb\r\n", "a\r\no", "a\r\nt\r\n", "a\r\no\r\nt\r\n"]);
  const more = parseDiff3("<<<<<<< Yours\no\n||||||| Base\n=======\n>>>>>>> Theirs\nend");
  expect(withFileEnds(more, { ours: "o\nend", base: "end", theirs: "end" })).toEqual(more);
});
