import { describe, expect, it } from "vitest";
import type { FileChange } from "../../api/types";
import type { Hunk, HunkLine } from "../../api/partial";
import {
  allSelected, blockState, changeBlocks, hunksSignature, initialSelection, isSelected, pruneSelections, selectionState,
  toggleLines, toPartialSelection,
} from "./selection";

/** Build a hunk from compact line specs like " a", "-b", "+B". */
function hunk(index: number, oldStart: number, newStart: number, specs: string[]): Hunk {
  let o = oldStart, n = newStart;
  const lines: HunkLine[] = specs.map((s) => {
    const kind = s[0] as HunkLine["kind"];
    const l: HunkLine = { kind, text: s.slice(1), oldNo: kind === "+" ? null : o, newNo: kind === "-" ? null : n, noEol: false };
    if (kind !== "+") o++;
    if (kind !== "-") n++;
    return l;
  });
  return { index, oldStart, oldLines: o - oldStart, newStart, newLines: n - newStart, header: "", lines };
}

// hunk 0: two blocks ("-b +B" and "+x"); hunk 1: deletion-only block
const H = [
  hunk(0, 1, 1, [" a", "-b", "+B", " c", "+x", " d"]),
  hunk(1, 20, 21, [" p", "-q", " r"]),
];

describe("selection", () => {
  it("all / none / initial selection", () => {
    expect(allSelected(H)).toEqual({ 0: [1, 2, 4], 1: [1] });
    expect(selectionState(H, allSelected(H))).toBe("all");
    expect(selectionState(H, {})).toBe("none");
    expect(selectionState(H, { 0: [], 1: [] })).toBe("none");
    expect(initialSelection(H, true)).toEqual(allSelected(H));
    expect(initialSelection(H, false)).toEqual({});
  });

  it("toggling a block selects it, toggling again deselects it", () => {
    const s1 = toggleLines({}, 0, [1, 2]);
    expect(s1).toEqual({ 0: [1, 2] });
    expect(selectionState(H, s1)).toBe("partial");
    expect(toggleLines(s1, 0, [1, 2])).toEqual({});
  });

  it("toggling a partially selected block selects all of it", () => {
    expect(toggleLines({ 0: [2] }, 0, [1, 2])).toEqual({ 0: [1, 2] });
  });

  it("toggles single lines and keeps indexes sorted", () => {
    let s = toggleLines(allSelected(H), 0, [2]);
    expect(s).toEqual({ 0: [1, 4], 1: [1] });
    expect(isSelected(s, 0, 2)).toBe(false);
    expect(isSelected(s, 0, 1)).toBe(true);
    s = toggleLines(s, 0, [2]);
    expect(s[0]).toEqual([1, 2, 4]);
    expect(selectionState(H, s)).toBe("all");
  });

  it("ignores context lines when computing state", () => {
    expect(selectionState(H, { 0: [0, 1, 2, 3, 4, 5], 1: [0, 1, 2] })).toBe("all");
  });

  it("finds change blocks with their anchor line in the new file", () => {
    const b = changeBlocks(H);
    expect(b).toEqual([
      { hunk: 0, lines: [1, 2], anchor: 2 },
      { hunk: 0, lines: [4], anchor: 4 },
      // deletion only: anchored to the next new line
      { hunk: 1, lines: [1], anchor: 22 },
    ]);
    expect(blockState({ 0: [1] }, b[0])).toBe("mixed");
    expect(blockState({ 0: [1, 2] }, b[0])).toBe("on");
    expect(blockState({}, b[0])).toBe("off");
  });

  it("anchors a deletion at the end of the file to the previous line", () => {
    const h = [hunk(0, 5, 5, [" y", "-z"])];
    expect(changeBlocks(h)[0].anchor).toBe(5);
    const empty = [hunk(0, 1, 0, ["-only"])];
    expect(changeBlocks(empty)[0].anchor).toBe(1);
  });

  it("converts to the backend selection, skipping empty hunks", () => {
    expect(toPartialSelection("a b.txt", { 1: [1], 0: [], 3: [4, 2] })).toEqual({ path: "a b.txt", lines: [[1, [1]], [3, [2, 4]]] });
  });

  it("signature changes when hunks change", () => {
    expect(hunksSignature(H)).toBe(hunksSignature(H.map((h) => ({ ...h }))));
    const changed = [H[0], hunk(1, 20, 21, [" p", "-q", "+Q", " r"])];
    expect(hunksSignature(changed)).not.toBe(hunksSignature(H));
  });

  it("prunes selections of files that are gone or no longer modified", () => {
    const fc = (path: string, kind: FileChange["kind"]): FileChange => ({ path, origPath: null, kind });
    const sel = { a: { 0: [1] }, b: { 0: [1] }, c: { 0: [1] } };
    const r = pruneSelections(sel, [fc("a", "Modified"), fc("b", "Added")]);
    expect(Object.keys(r)).toEqual(["a"]);
    // unchanged input keeps identity (no needless store updates)
    const input = { a: { 0: [1] } };
    expect(pruneSelections(input, [fc("a", "Modified")])).toBe(input);
  });
});
