import { describe, expect, it } from "vitest";
import type { CommitInfo, FileChange } from "../../api/types";
import type { FileRevision } from "../../api/history";
import { canShowHistory, compareFileDiff, compareLabel, compareTab, historyTab, localHistoryPath, renamedFrom, revisionDiff } from "./requests";

const commit = (hash: string, parents: string[]): CommitInfo => ({
  hash, shortHash: hash.slice(0, 7), parents, authorName: "Lee", authorEmail: "l@e", authorTime: 0, subject: "s", body: "", refs: [],
});
const rev = (path: string, kind: FileRevision["kind"], origPath: string | null = null, parents = ["p".repeat(40)]): FileRevision =>
  ({ commit: commit("a".repeat(40), parents), path, origPath, kind });

describe("revisionDiff", () => {
  it("diffs a modification against the first parent", () => {
    expect(revisionDiff(rev("src/문서 파일.txt", "Modified"))).toEqual({
      title: `문서 파일.txt (${"a".repeat(8)})`, path: "src/문서 파일.txt", leftPath: "src/문서 파일.txt", leftRev: `${"a".repeat(40)}^1`, rightRev: "a".repeat(40),
    });
  });
  it("uses the parent path for a rename", () => {
    const d = revisionDiff(rev("new/b.txt", "Renamed", "old/a.txt"));
    expect(d.leftPath).toBe("old/a.txt");
    expect(d.path).toBe("new/b.txt");
    expect(d.leftRev).toBe(`${"a".repeat(40)}^1`);
  });
  it("has no left side for an added file or a root commit", () => {
    expect(revisionDiff(rev("a.txt", "Added")).leftRev).toBeNull();
    expect(revisionDiff(rev("a.txt", "Modified", null, [])).leftRev).toBeNull();
  });
});

describe("tabs", () => {
  it("builds the history tab request", () => {
    expect(historyTab("dir/한글 파일.txt")).toEqual({ kind: "history", title: "History: 한글 파일.txt", path: "dir/한글 파일.txt", leftRev: null, rightRev: null });
  });
  it("builds the compare tab request", () => {
    expect(compareTab("main", "origin/feature")).toEqual({
      kind: "compare", title: "Compare: main ↔ origin/feature", path: "", leftRev: null, rightRev: null, data: { a: "main", b: "origin/feature" },
    });
    expect(compareLabel("main")).toBe("Compare with 'main'");
  });
  it("diffs a changed file between branch tips", () => {
    const c: FileChange = { path: "b.txt", origPath: "a.txt", kind: "Renamed" };
    expect(compareFileDiff(c, "main", "feature")).toEqual({ title: "b.txt (main ↔ feature)", path: "b.txt", leftPath: "a.txt", leftRev: "main", rightRev: "feature" });
  });
});

describe("helpers", () => {
  it("enables Show History for exactly one tracked file", () => {
    const f = (kind: FileChange["kind"]): FileChange => ({ path: "x", origPath: null, kind });
    expect(canShowHistory([f("Modified")])).toBe(true);
    expect(canShowHistory([f("Deleted")])).toBe(true);
    expect(canShowHistory([f("Renamed")])).toBe(true);
    expect(canShowHistory([f("Unversioned")])).toBe(false);
    expect(canShowHistory([f("Added")])).toBe(false);
    expect(canShowHistory([])).toBe(false);
    expect(canShowHistory([f("Modified"), f("Modified")])).toBe(false);
  });
  it("uses the committed path of a locally renamed file", () => {
    expect(localHistoryPath({ path: "new.txt", origPath: "old.txt", kind: "Renamed" })).toBe("old.txt");
    expect(localHistoryPath({ path: "a.txt", origPath: null, kind: "Modified" })).toBe("a.txt");
  });
  it("shows the path only when it differs from the tab's file", () => {
    expect(renamedFrom(rev("a.txt", "Modified"), "a.txt")).toBeNull();
    expect(renamedFrom(rev("old/a.txt", "Modified"), "new/a.txt")).toBe("old/a.txt");
  });
});
