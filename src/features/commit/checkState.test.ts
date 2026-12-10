import { describe, expect, it } from "vitest";
import { nextChecked, treeCheckState } from "./checkState";
import type { FileChange } from "../../api/types";

const fc = (path: string, kind: FileChange["kind"]): FileChange => ({ path, origPath: null, kind });

describe("nextChecked", () => {
  it("checks new tracked changes, leaves new unversioned unchecked", () => {
    const r = nextChecked(new Set(), new Set(), [fc("a", "Modified"), fc("b", "Unversioned"), fc("c", "Deleted")]);
    expect([...r].sort()).toEqual(["a", "c"]);
  });
  it("keeps user's unchecks for already-known paths", () => {
    const r = nextChecked(new Set(["c"]), new Set(["a", "c"]), [fc("a", "Modified"), fc("c", "Modified")]);
    expect([...r]).toEqual(["c"]);
  });
  it("drops paths that disappeared", () => {
    const r = nextChecked(new Set(["a", "gone"]), new Set(["a", "gone"]), [fc("a", "Modified")]);
    expect([...r]).toEqual(["a"]);
  });
});

describe("treeCheckState", () => {
  const files = [fc("a", "Modified"), fc("b", "Modified")];
  it("on / off / mixed from file checkboxes", () => {
    expect(treeCheckState(files, new Set(["a", "b"]))).toBe("on");
    expect(treeCheckState(files, new Set())).toBe("off");
    expect(treeCheckState(files, new Set(["a"]))).toBe("mixed");
  });
  it("a file with partially selected changes is mixed, and so is its folder", () => {
    expect(treeCheckState([files[0]], new Set(["a"]), new Set(["a"]))).toBe("mixed");
    expect(treeCheckState(files, new Set(["a", "b"]), new Set(["b"]))).toBe("mixed");
    expect(treeCheckState(files, new Set(["a", "b"]), new Set())).toBe("on");
  });
});
