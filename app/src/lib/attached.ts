// What the Job tab says of files that were not attached (HOME-08, ERRUI-07).

import type { Attached } from "./api";
import { describeError } from "./errors";
import { t } from "./i18n.svelte";

/** The texts of the one notice for the `refused` files of one choice: each by its name with its reason. */
export function refusedFiles(refused: Attached["refused"]) {
  return {
    code: refused[0].error.code,
    title: t("files.refused", { n: refused.length }),
    message: refused.map((r) => `${r.path.split(/[\\/]/).pop()}: ${describeError(r.error, "files").message}`).join("\n"),
    detail: refused.map((r) => `${r.path}: ${r.error.detail ?? r.error.code}`).join("\n"),
  };
}
