import { describe, expect, it } from "vitest";
import { chosenText, parseDiff3, resultText, withFileEnds } from "./diff3";
import { forEditor, matchLines, restoreEndings, splitLines } from "./lineEndings";

const conflict = (ours: string, base: string, theirs: string) => `<<<<<<< Yours\n${ours}||||||| Base\n${base}=======\n${theirs}>>>>>>> Theirs\n`;

describe("restoreEndings", () => {
  const source = "a\r\nb\nc\r\nd\re\n\r\nlast";
  it("gives back every byte of what was not changed", () => {
    for (const s of [source, "", "\n", "\r\n", "x", "x\r\n", "\r", "\ufeffx\r\ny\n"]) expect(restoreEndings(forEditor(s), s)).toBe(s);
  });

  it("keeps the endings around a change", () => {
    expect(restoreEndings("a\nb\nNEW\nd\ne\n\nlast", source)).toBe("a\r\nb\nNEW\nd\re\n\r\nlast");
    expect(restoreEndings("a\nn1\nn2\nb\nc\nd\ne\n\nlast", source)).toBe("a\r\nn1\r\nn2\r\nb\nc\r\nd\re\n\r\nlast");
    expect(restoreEndings("b\nc\ne\n\nlast\nmore", source)).toBe("b\nc\r\ne\n\r\nlast\r\nmore");
    expect(restoreEndings("a\nb", source)).toBe("a\r\nb");
  });

  it("knows the lines of the other sides", () => {
    expect(restoreEndings("a\nfrom them\nb\n", "a\nb\n", ["a\nfrom them\r\n"])).toBe("a\nfrom them\r\nb\n");
  });

  it("changes nothing but endings, whatever was edited", () => {
    let seed = 7;
    const rnd = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
    for (let round = 0; round < 500; round++) {
      const src = Array.from({ length: rnd(30) }, () => `${"abcd"[rnd(4)]}${["\n", "\r\n", "\r"][rnd(3)]}`).join("");
      const lines = forEditor(src).split("\n");
      for (let e = rnd(6); e > 0; e--) lines.splice(rnd(lines.length + 1), rnd(3), ...Array.from({ length: rnd(3) }, () => "abcdz"[rnd(5)]));
      const edited = lines.join("\n");
      expect(forEditor(restoreEndings(edited, src))).toBe(edited);
    }
  });
});

it("matches the longest common lines, in order", () => {
  let seed = 11;
  const rnd = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (let round = 0; round < 500; round++) {
    const make = () => Array.from({ length: rnd(12) }, () => "abc"[rnd(3)]);
    const a = make(), b = make();
    const m = [...matchLines(a, b)];
    const used = m.filter((x) => x >= 0);
    expect(used).toEqual([...new Set(used)].sort((x, y) => x - y));
    m.forEach((x, i) => { if (x >= 0) expect(a[x]).toBe(b[i]); });
    const lcs = a.reduce((row, ca) => {
      const next = [0];
      b.forEach((cb, j) => next.push(ca === cb ? row[j] + 1 : Math.max(row[j + 1], next[j])));
      return next;
    }, new Array(b.length + 1).fill(0));
    expect(used.length).toBe(lcs[b.length]);
  }
});

it("gives up on huge differences without losing a line", () => {
  const a = Array.from({ length: 9000 }, (_, i) => `a${i}\r\n`).join("");
  const b = Array.from({ length: 9000 }, (_, i) => `b${i}`).join("\n");
  expect(splitLines(restoreEndings(b, a)).length).toBe(9000);
});

/** What the window does: conflicts are found by their place in the editor's text, and their sides put there. */
it("each choice gives the file as if it was made of the bytes of that side", () => {
  const merged = `l1\r\nl2\nl3\r\n${conflict("ours\r\n", "base\n", "theirs\n")}m1\nm2\r\n${conflict("", "gone\r\n", "x\r\ny\n")}end\r\n`;
  const segments = parseDiff3(merged);
  const editable = parseDiff3(forEditor(merged));
  const start = resultText(editable, [null, null]);
  for (const c1 of [null, "ours", "theirs", "both"] as const) for (const c2 of [null, "ours", "theirs", "both"] as const) {
    let text = start.text;
    // from the end, so that the places stay right
    ([[1, c2], [0, c1]] as const).forEach(([i, c]) => {
      const seg = editable.filter((s) => s.kind === "conflict")[i];
      text = text.slice(0, start.offsets[i].from) + chosenText(seg, c) + text.slice(start.offsets[i].to);
    });
    const want = resultText(segments, [c1, c2]).text;
    expect(restoreEndings(text, want)).toBe(want);
  }
});

/** `git merge-file` ends the last line of each side with the ending that the text has, `\n` or `\r\n`. */
it("keeps a carriage return at the end of the file", () => {
  for (const added of ["\n", "\r\n"]) for (const [o, t] of [["x\r", "y\r"], ["x\r", "y"], ["x", "y\r"], ["x\r\r", "y"], ["x\n", "y\r"], ["", "y\r"]]) {
    const git = (s: string) => (!s || s.endsWith("\n") ? s : s + added);
    const file = { ours: `a${added}${o}`, base: `a${added}b`, theirs: `a${added}${t}` };
    const merged = `a${added}` + conflict(git(o), git("b"), git(t)).replace(/(Yours|Base|=======|Theirs)\n/g, `$1${added}`);
    const segments = withFileEnds(parseDiff3(merged), file);
    for (const [choice, want] of [["ours", file.ours], ["theirs", file.theirs], [null, file.base], ["both", file.ours + (git(o) === o ? "" : added) + t]] as const) {
      const text = resultText(segments, [choice]).text;
      expect(text).toBe(want);
      expect(restoreEndings(forEditor(text), text)).toBe(want);
    }
  }
});
