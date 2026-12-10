import { describe, expect, it } from "vitest";
import { formatDate, looksLikeHash } from "./format";

describe("formatDate", () => {
  const now = new Date(2026, 11, 10, 15, 0, 0);
  const s = (d: Date) => Math.floor(d.getTime() / 1000);
  it("shows Today / Yesterday with time", () => {
    expect(formatDate(s(new Date(2026, 11, 10, 9, 5)), now)).toBe("Today 09:05");
    expect(formatDate(s(new Date(2026, 11, 9, 23, 59)), now)).toBe("Yesterday 23:59");
  });
  it("shows short date for older commits", () => {
    expect(formatDate(s(new Date(2026, 0, 3, 14, 2)), now)).toBe("26.01.03 14:02");
  });
});

describe("looksLikeHash", () => {
  it("accepts 4-40 hex chars only", () => {
    expect(looksLikeHash("a1b2")).toBe(true);
    expect(looksLikeHash("A1B2C3D")).toBe(true);
    expect(looksLikeHash("abc")).toBe(false);
    expect(looksLikeHash("fix bug")).toBe(false);
    expect(looksLikeHash("g123")).toBe(false);
  });
});
