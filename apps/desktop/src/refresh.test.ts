import { describe, expect, it, vi } from "vitest";
import { REFRESH_INTERVAL_MS, createSingleFlight } from "./refresh";

describe("session refresh", () => {
  it("skips a poll while the previous refresh is still running", async () => {
    let release: (value: void | PromiseLike<void>) => void = () => undefined;
    let calls = 0;
    const task = vi.fn(() => {
      calls += 1;
      return calls === 1
        ? new Promise<void>((resolve) => { release = resolve; })
        : Promise.resolve();
    });
    const refresh = createSingleFlight(task);

    const first = refresh();
    const skipped = refresh();
    expect(task).toHaveBeenCalledTimes(1);
    release(undefined);
    await Promise.all([first, skipped]);
    await refresh();
    expect(task).toHaveBeenCalledTimes(2);
  });

  it("uses a five second interval", () => {
    expect(REFRESH_INTERVAL_MS).toBe(5_000);
  });
});
