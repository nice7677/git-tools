export type Segment =
  | { kind: "common"; text: string }
  | { kind: "conflict"; ours: string; base: string; theirs: string; atEnd?: Record<Side, string> };

export type Side = "ours" | "base" | "theirs";

export type Choice = "base" | "ours" | "theirs" | "both" | null;

const M_START = "<<<<<<< Yours";
const M_BASE = "||||||| Base";
const M_SEP = "=======";
const M_END = ">>>>>>> Theirs";

/** Split text into lines, keeping each line's terminator. */
function lines(text: string): string[] {
  return text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
}

const bare = (l: string) => l.replace(/\r?\n$/, "");

/** Parse `git merge-file --diff3 -L Yours -L Base -L Theirs` output. Only exact marker lines count. */
export function parseDiff3(text: string): Segment[] {
  const out: Segment[] = [];
  let common = "";
  const all = lines(text);
  let i = 0;
  while (i < all.length) {
    if (bare(all[i]) !== M_START) { common += all[i++]; continue; }
    // try to read a full conflict block
    const parts: string[][] = [[], [], []];
    let stage = 0;
    let j = i + 1;
    let done = false;
    for (; j < all.length; j++) {
      const b = bare(all[j]);
      if (stage === 0 && b === M_BASE) { stage = 1; continue; }
      if (stage === 1 && b === M_SEP) { stage = 2; continue; }
      if (stage === 2 && b === M_END) { done = true; break; }
      parts[stage].push(all[j]);
    }
    if (!done) { common += all.slice(i).join(""); break; }
    if (common) { out.push({ kind: "common", text: common }); common = ""; }
    out.push({ kind: "conflict", ours: parts[0].join(""), base: parts[1].join(""), theirs: parts[2].join("") });
    i = j + 1;
  }
  if (common) out.push({ kind: "common", text: common });
  return out;
}

/**
 * `git merge-file` ends every side of a conflict with a line ending, also where the file has none at its end.
 * `atEnd` then holds the sides as they are in the files. A `\r` before what git has added can belong to the file.
 */
export function withFileEnds(segments: Segment[], files: Record<Side, string | null>): Segment[] {
  const last = segments[segments.length - 1];
  if (last?.kind !== "conflict") return segments;
  const end = (s: Side) => {
    const file = files[s] ?? "\n";
    if (file.endsWith("\n")) return last[s];
    const less = last[s].replace(/\n$/, "");
    return file.endsWith(less) ? less : less.replace(/\r$/, "");
  };
  return [...segments.slice(0, -1), { ...last, atEnd: { ours: end("ours"), base: end("base"), theirs: end("theirs") } }];
}

export function chosenText(seg: Extract<Segment, { kind: "conflict" }>, choice: Choice): string {
  const sides = seg.atEnd ?? seg;
  switch (choice) {
    case "ours": return sides.ours;
    case "theirs": return sides.theirs;
    case "both": return sides.theirs ? seg.ours + sides.theirs : sides.ours;
    default: return sides.base;
  }
}

const countLines = (s: string) => lines(s).length;

/** Build the merge result; `ranges[i]` is the 1-based inclusive line range of conflict i (end < start when empty). */
export function resultText(segments: Segment[], choices: Choice[]): {
  text: string; ranges: { start: number; end: number }[]; offsets: { from: number; to: number }[];
} {
  let text = "";
  let line = 1;
  let c = 0;
  const ranges: { start: number; end: number }[] = [];
  const offsets: { from: number; to: number }[] = [];
  for (const s of segments) {
    if (s.kind === "common") {
      text += s.text;
      line += countLines(s.text);
    } else {
      const t = chosenText(s, choices[c++] ?? null);
      const n = countLines(t);
      ranges.push({ start: line, end: line + n - 1 });
      offsets.push({ from: text.length, to: text.length + t.length });
      text += t;
      line += n;
    }
  }
  return { text, ranges, offsets };
}
