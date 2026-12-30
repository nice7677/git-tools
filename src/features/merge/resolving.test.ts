import { describe, expect, it, vi } from "vitest";
import { resolving, useResolving } from "./resolving";

const pending = () => { let done!: () => void; return { promise: new Promise<void>((r) => { done = r; }), done: () => done() }; };

describe("resolving", () => {
  it("takes no second answer until the first one is done and shown", async () => {
    const git = pending(), shown = pending();
    const first = resolving(() => git.promise, () => shown.promise);
    const second = vi.fn(async () => {});
    await resolving(second, async () => {});
    git.done();
    await Promise.resolve();
    await resolving(second, async () => {});
    expect(second).not.toHaveBeenCalled();
    expect(useResolving.getState().busy).toBe(true);
    shown.done();
    await first;
    await resolving(second, async () => {});
    expect(second).toHaveBeenCalledTimes(1);
    expect(useResolving.getState().busy).toBe(false);
  });

  it("is ready again after a failure", async () => {
    await expect(resolving(() => Promise.reject(new Error("x")), async () => {})).rejects.toThrow("x");
    expect(useResolving.getState().busy).toBe(false);
  });
});
