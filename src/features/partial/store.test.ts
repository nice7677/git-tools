import { beforeEach, describe, expect, it } from "vitest";
import type { Hunk } from "../../api/partial";
import type { FileChange } from "../../api/types";
import { usePartial } from "./store";

const fc = (path: string, kind: FileChange["kind"] = "Modified"): FileChange => ({ path, origPath: null, kind });
const H: Hunk[] = [{
  index: 0, oldStart: 1, oldLines: 2, newStart: 1, newLines: 2, header: "",
  lines: [
    { kind: " ", text: "a", oldNo: 1, newNo: 1, noEol: false },
    { kind: "-", text: "b", oldNo: 2, newNo: null, noEol: false },
    { kind: "+", text: "B", oldNo: null, newNo: 2, noEol: false },
  ],
}];
const st = () => usePartial.getState();

describe("partial store", () => {
  beforeEach(() => usePartial.setState({ checked: new Set(), known: new Set(), selections: {}, sigs: {} }));

  it("new tracked changes start checked", () => {
    st().syncChanges([fc("a"), fc("n", "Unversioned")]);
    expect([...st().checked]).toEqual(["a"]);
  });

  it("partial selection keeps the file checked and records the signature", () => {
    st().syncChanges([fc("a")]);
    st().setSelection("a", H, { 0: [2] });
    expect(st().selections).toEqual({ a: { 0: [2] } });
    expect(st().sigs.a).toBeTruthy();
    expect(st().checked.has("a")).toBe(true);
  });

  it("selecting everything or nothing becomes a whole-file check state", () => {
    st().syncChanges([fc("a")]);
    st().setSelection("a", H, { 0: [1, 2] });
    expect(st().selections).toEqual({});
    expect(st().checked.has("a")).toBe(true);
    st().setSelection("a", H, {});
    expect(st().selections).toEqual({});
    expect(st().checked.has("a")).toBe(false);
    // selecting part of an unchecked file checks it
    st().setSelection("a", H, { 0: [1] });
    expect(st().checked.has("a")).toBe(true);
  });

  it("file checkbox clears the partial selection", () => {
    st().syncChanges([fc("a")]);
    st().setSelection("a", H, { 0: [2] });
    st().setChecked(["a"], false);
    expect(st().selections).toEqual({});
    expect(st().checked.has("a")).toBe(false);
  });

  it("selections of files gone from the changes are dropped", () => {
    st().syncChanges([fc("a"), fc("b")]);
    st().setSelection("a", H, { 0: [2] });
    st().setSelection("b", H, { 0: [2] });
    st().syncChanges([fc("b")]);
    expect(Object.keys(st().selections)).toEqual(["b"]);
    expect(Object.keys(st().sigs)).toEqual(["b"]);
    st().clearSelections();
    expect(st().selections).toEqual({});
  });
});
