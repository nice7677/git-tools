import { describe, expect, it } from "vitest";
import { filterBranches } from "./filterBranches";
import type { BranchInfo } from "../../api/types";

const b = (name: string, isRemote = false, isCurrent = false): BranchInfo =>
  ({ name, isRemote, isCurrent, upstream: null, ahead: 0, behind: 0, lastCommitTime: 0 });

describe("filterBranches", () => {
  const all = [b("zeta"), b("main", false, true), b("Feature/Login"), b("origin/main", true), b("origin/feature/login", true)];

  it("splits local/remote, current first then by name", () => {
    const r = filterBranches(all, "");
    expect(r.local.map((x) => x.name)).toEqual(["main", "Feature/Login", "zeta"]);
    expect(r.remote.map((x) => x.name)).toEqual(["origin/feature/login", "origin/main"]);
  });

  it("filters case-insensitively by substring", () => {
    const r = filterBranches(all, "LOGIN");
    expect(r.local.map((x) => x.name)).toEqual(["Feature/Login"]);
    expect(r.remote.map((x) => x.name)).toEqual(["origin/feature/login"]);
  });

  it("returns empty groups when nothing matches", () => {
    const r = filterBranches(all, "nope");
    expect(r.local).toEqual([]);
    expect(r.remote).toEqual([]);
  });
});
