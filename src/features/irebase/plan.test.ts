import { describe, expect, it } from "vitest";
import type { CommitInfo } from "../../api/types";
import { classifyOutcome, initialPlan, isNoop, moveRow, setAction, setMessage, toEntries, validatePlan } from "./plan";

const commit = (n: number, body = ""): CommitInfo => ({
  hash: `h${n}`.padEnd(40, "0"), shortHash: `h${n}`, parents: [], authorName: "a", authorEmail: "e", authorTime: 0, subject: `s${n}`, body, refs: [],
});
const commits = [commit(1), commit(2, "details"), commit(3)];

describe("initialPlan", () => {
  it("picks every commit, keeping order, with the full message ready for reword", () => {
    const p = initialPlan(commits);
    expect(p.map((r) => r.action)).toEqual(["Pick", "Pick", "Pick"]);
    expect(p.map((r) => r.shortHash)).toEqual(["h1", "h2", "h3"]);
    expect(p[0].message).toBe("s1");
    expect(p[1].message).toBe("s2\n\ndetails");
  });
});

describe("moveRow", () => {
  it("moves a row up or down", () => {
    const p = initialPlan(commits);
    expect(moveRow(p, 1, -1).map((r) => r.shortHash)).toEqual(["h2", "h1", "h3"]);
    expect(moveRow(p, 1, 1).map((r) => r.shortHash)).toEqual(["h1", "h3", "h2"]);
  });
  it("returns the same array when the move is out of bounds", () => {
    const p = initialPlan(commits);
    expect(moveRow(p, 0, -1)).toBe(p);
    expect(moveRow(p, 2, 1)).toBe(p);
  });
  it("does not mutate the input", () => {
    const p = initialPlan(commits);
    moveRow(p, 0, 1);
    expect(p.map((r) => r.shortHash)).toEqual(["h1", "h2", "h3"]);
  });
});

describe("setAction / setMessage", () => {
  it("updates one row immutably", () => {
    const p = initialPlan(commits);
    const q = setAction(p, 1, "Squash");
    expect(q[1].action).toBe("Squash");
    expect(p[1].action).toBe("Pick");
    const m = setMessage(q, 0, "new");
    expect(m[0].message).toBe("new");
    expect(q[0].message).toBe("s1");
  });
});

describe("validatePlan", () => {
  it("accepts a normal plan", () => {
    expect(validatePlan(initialPlan(commits))).toBeNull();
  });
  it("rejects an empty plan", () => {
    expect(validatePlan([])).toMatch(/nothing/i);
  });
  it("rejects squash or fixup as the first kept commit", () => {
    const p = initialPlan(commits);
    expect(validatePlan(setAction(p, 0, "Squash"))).toMatch(/first/i);
    expect(validatePlan(setAction(p, 0, "Fixup"))).toMatch(/first/i);
    expect(validatePlan(setAction(setAction(p, 0, "Drop"), 1, "Fixup"))).toMatch(/first/i);
    expect(validatePlan(setAction(p, 1, "Squash"))).toBeNull();
  });
  it("allows dropping everything", () => {
    const p = initialPlan(commits).map((r) => ({ ...r, action: "Drop" as const }));
    expect(validatePlan(p)).toBeNull();
  });
  it("requires a message for reword", () => {
    const p = setAction(initialPlan(commits), 1, "Reword");
    expect(validatePlan(p)).toBeNull();
    expect(validatePlan(setMessage(p, 1, "  \n "))).toMatch(/message/i);
    // the message of a non-reword row is irrelevant
    expect(validatePlan(setMessage(initialPlan(commits), 1, ""))).toBeNull();
  });
});

describe("toEntries", () => {
  it("sends the message only for reword", () => {
    const p = setAction(setMessage(initialPlan(commits), 0, "x"), 1, "Reword");
    expect(toEntries(p)).toEqual([
      { hash: commits[0].hash, action: "Pick", message: null },
      { hash: commits[1].hash, action: "Reword", message: "s2\n\ndetails" },
      { hash: commits[2].hash, action: "Pick", message: null },
    ]);
  });
});

describe("isNoop", () => {
  it("is true only when every commit is picked in the original order", () => {
    const p = initialPlan(commits);
    expect(isNoop(p, commits)).toBe(true);
    expect(isNoop(moveRow(p, 0, 1), commits)).toBe(false);
    expect(isNoop(setAction(p, 2, "Drop"), commits)).toBe(false);
    expect(isNoop(setAction(p, 2, "Reword"), commits)).toBe(false);
  });
});

describe("classifyOutcome", () => {
  it("recognises conflicts", () => {
    expect(classifyOutcome("Auto-merging f.txt\nCONFLICT (content): Merge conflict in f.txt\nerror: could not apply 1234567... two\n")).toBe("conflict");
  });
  it("recognises an edit stop", () => {
    expect(classifyOutcome("Rebasing (2/3)\rStopped at 1234567...  c2\nYou can amend the commit now, with\n\n  git commit --amend \n")).toBe("edit");
  });
  it("recognises a failed exec (reword)", () => {
    expect(classifyOutcome("Executing: git commit --amend --only -F msg\nwarning: execution failed: git commit\n")).toBe("execFailed");
  });
  it("otherwise is done", () => {
    expect(classifyOutcome("Successfully rebased and updated refs/heads/main.\n")).toBe("done");
  });
});
