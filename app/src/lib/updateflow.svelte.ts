// Installing a newer version of the app, from the question to the restart.
// Kept outside the banner: the library goes away when a job is opened while
// the download runs, and the install goes on (HOME-03). The app restarts
// only once the open job may be left, as on closing the window.

import { api } from "./api";
import { t } from "./i18n.svelte";
import { isBusy, mayLeave } from "./leave";
import { dismissKey, notify, notifyError } from "./notify.svelte";
import type { AvailableUpdate, UpdateProgress } from "./types";
import { installQuestion } from "./update";

const READY = "update-ready";

export const updateFlow = $state({
  update: null as AvailableUpdate | null,
  /**
   * `asking`: the question is open; `installing`: the download and what
   * follows it; `ready`: only the restart is left, and the user's work holds
   * it; `restarting`: the open job is asked, then the app ends.
   */
  phase: "offered" as "offered" | "asking" | "installing" | "ready" | "restarting",
  /** The download's progress; null before its first report. */
  progress: null as UpdateProgress | null,
  /** The banner is on the screen, so no notice need offer the restart too. */
  banner: false,
});

/** The banner came on the screen: asks for a newer version and takes over from the notice. Returns what to do when it goes. */
export function showBanner(): () => void {
  updateFlow.banner = true;
  dismissKey(READY);
  api.updateCheck().then(
    (found) => {
      // What is being installed stays what was offered.
      if (updateFlow.phase === "offered") updateFlow.update = found;
    },
    () => {},
  );
  return () => {
    updateFlow.banner = false;
    if (updateFlow.phase === "ready") offerRestart();
  };
}

/** The Install button: one question and one install, however often it is pressed (HOME-04). */
export async function installUpdate(): Promise<void> {
  const { update } = updateFlow;
  if (!update || updateFlow.phase !== "offered") return;
  updateFlow.phase = "asking";
  try {
    if (!(await confirm(installQuestion(t, update)))) {
      updateFlow.phase = "offered";
      return;
    }
    updateFlow.progress = null;
    updateFlow.phase = "installing";
    await api.updateInstall((p) => (updateFlow.progress = p));
  } catch (e) {
    updateFlow.phase = "offered";
    notifyError(e, "update");
    return;
  }
  // The user agreed to the restart, but may have opened a job since: it is
  // saved first, and work that cannot be saved or is under way is never cut
  // off, nor asked about out of the blue. The restart is offered then.
  await restart("quiet");
}

/** The Restart button: the open job's guard asks as it does when the window closes. */
export const restartUpdate = () => (updateFlow.phase === "ready" ? restart("ask") : Promise.resolve());

async function restart(mode: "quiet" | "ask") {
  updateFlow.phase = "restarting";
  try {
    if ((mode === "ask" || !isBusy()) && (await mayLeave(mode))) await api.updateRestart();
  } catch (e) {
    notifyError(e, "update");
  }
  // Still running: held by the open job, or the restart failed.
  updateFlow.phase = "ready";
  if (!updateFlow.banner) offerRestart();
}

function offerRestart() {
  if (!updateFlow.update) return;
  notify({
    kind: "info",
    title: t("update.ready", { version: updateFlow.update.version }),
    message: t("update.readyHint"),
    sticky: true,
    key: READY,
    action: { label: t("update.restart"), run: restartUpdate },
  });
}
