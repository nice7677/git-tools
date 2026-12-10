import { describe, expect, it } from "vitest";
import { ageShade, blameLabel, isUncommitted } from "./format";

describe("annotate format", () => {
  const t = Math.floor(new Date(2026, 0, 3, 14, 2).getTime() / 1000);
  it("labels committed and uncommitted lines", () => {
    expect(blameLabel({ hash: "a".repeat(40), author: "Lee", time: t, summary: "s" })).toBe("2026-01-03  Lee");
    const u = { hash: "0".repeat(40), author: "Not Committed Yet", time: t, summary: "" };
    expect(isUncommitted(u)).toBe(true);
    expect(blameLabel(u)).toBe("Not Committed Yet");
  });
  it("shades newer lines stronger", () => {
    expect(ageShade(100, 0, 100)).toBe(1);
    expect(ageShade(0, 0, 100)).toBe(0);
    expect(ageShade(50, 0, 100)).toBe(0.5);
    expect(ageShade(5, 5, 5)).toBe(1);
  });
});
