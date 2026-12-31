import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ updateCheck: vi.fn(), updateInstall: vi.fn(), updateRestart: vi.fn() }));
vi.mock("./api", () => ({ api }));
const leave = vi.hoisted(() => ({ isBusy: vi.fn(), mayLeave: vi.fn() }));
vi.mock("./leave", () => leave);

import { i18n } from "./i18n.svelte";
import { dismiss, toasts } from "./notify.svelte";
import { installUpdate, restartUpdate, showBanner, updateFlow } from "./updateflow.svelte";

/** A promise settled from outside. */
function held<T = void>() {
  let release!: (v: T) => void;
  const answer = new Promise<T>((r) => (release = r));
  return { answer, release };
}

const ask = vi.fn();

beforeEach(() => {
  i18n.locale = "en";
  vi.stubGlobal("confirm", ask);
  ask.mockReset().mockResolvedValue(true);
  api.updateCheck.mockReset().mockResolvedValue({ version: "9.9.0", notes: "" });
  api.updateInstall.mockReset().mockResolvedValue(undefined);
  api.updateRestart.mockReset().mockResolvedValue(undefined);
  leave.isBusy.mockReset().mockReturnValue(false);
  leave.mayLeave.mockReset().mockResolvedValue(true);
  Object.assign(updateFlow, { update: { version: "9.9.0", notes: "" }, phase: "offered", progress: null, banner: false });
});
afterEach(() => {
  for (const x of [...toasts]) dismiss(x.id);
  vi.unstubAllGlobals();
});

describe("installing an update", () => {
  it("asks and installs once, however often Install is pressed (HOME-04)", async () => {
    const question = held<boolean>();
    const download = held();
    ask.mockReturnValue(question.answer);
    api.updateInstall.mockReturnValue(download.answer);
    const first = installUpdate();
    await installUpdate();
    question.release(true);
    await vi.waitFor(() => expect(updateFlow.phase).toBe("installing"));
    await installUpdate();
    download.release();
    await first;
    expect(ask).toHaveBeenCalledOnce();
    expect(api.updateInstall).toHaveBeenCalledOnce();
  });

  it("restarts only after the open job said it may be left (HOME-03)", async () => {
    const guard = held<boolean>();
    leave.mayLeave.mockReturnValue(guard.answer);
    const done = installUpdate();
    await vi.waitFor(() => expect(leave.mayLeave).toHaveBeenCalledWith("quiet"));
    expect(api.updateRestart).not.toHaveBeenCalled();
    guard.release(true);
    await done;
    expect(api.updateRestart).toHaveBeenCalledOnce();
  });

  it("offers the restart instead when edits cannot be saved, and asks once it is pressed (HOME-03)", async () => {
    leave.mayLeave.mockResolvedValue(false);
    await installUpdate();
    expect(api.updateRestart).not.toHaveBeenCalled();
    expect(updateFlow.phase).toBe("ready");
    expect(toasts.map((x) => [x.title, x.sticky])).toEqual([["Tectora 9.9.0 is ready.", true]]);
    // The user stays once more, then discards the edits.
    await restartUpdate();
    expect(leave.mayLeave).toHaveBeenLastCalledWith("ask");
    expect(api.updateRestart).not.toHaveBeenCalled();
    leave.mayLeave.mockResolvedValue(true);
    await restartUpdate();
    expect(api.updateRestart).toHaveBeenCalledOnce();
  });

  it("never restarts over a drawing or a value being typed (HOME-03)", async () => {
    leave.isBusy.mockReturnValue(true);
    await installUpdate();
    expect(leave.mayLeave).not.toHaveBeenCalled();
    expect(api.updateRestart).not.toHaveBeenCalled();
    expect(updateFlow.phase).toBe("ready");
  });

  it("offers Install again after No and after a failed download", async () => {
    ask.mockResolvedValue(false);
    await installUpdate();
    expect([updateFlow.phase, api.updateInstall.mock.calls.length]).toEqual(["offered", 0]);
    ask.mockResolvedValue(true);
    api.updateInstall.mockRejectedValue({ code: "update_failed" });
    await installUpdate();
    expect(updateFlow.phase).toBe("offered");
    expect(toasts[0].code).toBe("update_failed");
    expect(api.updateRestart).not.toHaveBeenCalled();
  });

  it("stays ready to restart when the restart fails", async () => {
    api.updateRestart.mockRejectedValue({ code: "update_failed" });
    await installUpdate();
    expect(updateFlow.phase).toBe("ready");
    expect(toasts.map((x) => x.code)).toContain("update_failed");
  });
});

describe("the update banner", () => {
  it("finds the install still running when the library comes back (HOME-03)", async () => {
    const download = held();
    api.updateInstall.mockReturnValue(download.answer);
    showBanner()();
    const done = installUpdate();
    await vi.waitFor(() => expect(updateFlow.phase).toBe("installing"));
    showBanner();
    await Promise.resolve();
    expect(updateFlow.phase).toBe("installing");
    leave.mayLeave.mockResolvedValue(false);
    download.release();
    await done;
    expect(toasts, "the banner itself offers the restart").toEqual([]);
  });

  it("hands the restart over to a notice and back", async () => {
    updateFlow.phase = "ready";
    const gone = showBanner();
    expect(toasts).toHaveLength(0);
    gone();
    expect(toasts.map((x) => x.key)).toEqual(["update-ready"]);
    showBanner();
    expect(toasts).toHaveLength(0);
  });
});
