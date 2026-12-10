import { describe, expect, it } from "vitest";
import { buildTree, collectFiles } from "./buildTree";
import type { FileChange } from "../../api/types";

const fc = (path: string, kind: FileChange["kind"]): FileChange => ({ path, origPath: null, kind });

describe("buildTree", () => {
  it("orders groups conflicts, changes, unversioned and omits empty ones", () => {
    const t = buildTree([fc("b.txt", "Unversioned"), fc("a.txt", "Modified"), fc("c.txt", "Conflicted")]);
    expect(t.map((g) => g.label)).toEqual(["Merge Conflicts", "Changes", "Unversioned Files"]);
    const t2 = buildTree([fc("a.txt", "Modified")]);
    expect(t2.map((g) => g.label)).toEqual(["Changes"]);
  });

  it("groups files by directory, compresses single-child chains, dirs before files", () => {
    const t = buildTree([fc("z.txt", "Modified"), fc("src/main/java/A.java", "Modified"), fc("src/main/java/B.java", "Added")]);
    const changes = t[0];
    expect(changes.count).toBe(3);
    expect(changes.children!.map((n) => n.label)).toEqual(["src/main/java", "z.txt"]);
    const dir = changes.children![0];
    expect(dir.kind).toBe("dir");
    expect(dir.children!.map((n) => n.label)).toEqual(["A.java", "B.java"]);
  });

  it("does not compress a dir that has files and subdirs", () => {
    const t = buildTree([fc("a/x.txt", "Modified"), fc("a/b/y.txt", "Modified")]);
    const a = t[0].children![0];
    expect(a.label).toBe("a");
    expect(a.children!.map((n) => n.label)).toEqual(["b", "x.txt"]);
  });

  it("node ids are unique and collectFiles returns all file changes under a node", () => {
    const changes = [fc("a/x.txt", "Modified"), fc("a/b/y.txt", "Deleted"), fc("n.txt", "Unversioned")];
    const t = buildTree(changes);
    const ids: string[] = [];
    const walk = (n: { id: string; children?: any[] }) => { ids.push(n.id); n.children?.forEach(walk); };
    t.forEach(walk);
    expect(new Set(ids).size).toBe(ids.length);
    expect(collectFiles(t[0]).map((c) => c.path).sort()).toEqual(["a/b/y.txt", "a/x.txt"]);
  });

  it("flat mode lists files directly under the group", () => {
    const t = buildTree([fc("a/x.txt", "Modified"), fc("b.txt", "Modified")], { flat: true });
    expect(t[0].children!.map((n) => n.label)).toEqual(["b.txt", "x.txt"]);
  });
});
