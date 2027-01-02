// The Export dialog's two commands that write a file, over the bridge: each
// refusal keeps its own code on the way to the UI (ERR-05, ERR-06, PLAN-08 of
// the hunt 2026-12-31), and nothing is written.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { BRIDGE_URL } from "./env";

async function answer(cmd: string, args: Record<string, unknown>) {
  const res = await fetch(`${BRIDGE_URL}/${cmd}`, { method: "POST", body: JSON.stringify(args), headers: { "Content-Type": "text/plain" } });
  const r = await res.json();
  return r.err ? r.err.code : "ok";
}

test("a plan or picture that cannot be saved says why", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tectora-export-"));
  const wall = (x: number, y: number) => ({ start: { x, y }, pitch_deg: 35, eave_height: 3, overhang: 0.5 });
  const house = (x = 0) => ({ schema_version: 1, name: "Dům", parts: [{ name: "A", edges: [wall(x, 0), wall(12, 0), wall(12, 8), wall(0, 8)] }] });
  const plan = (name: string, project: unknown = house()) => answer("export_plan_file", { project, stamp: "s", path: path.join(dir, name), lineNames: {} });
  const png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  const picture = (name: string) => answer("save_png", { path: path.join(dir, name), bytes: png });

  for (const name of ["strecha.txt", "strecha", "Novák 12.5"]) expect(await plan(name), name).toBe("wrong_file_ending");
  for (const name of ["strecha.jpg", "strecha"]) expect(await picture(name), name).toBe("invalid_input");
  expect(await plan("a.pdf", house(1e9))).toBe("out_of_range");
  expect(await plan(path.join("gone", "a.pdf"))).toBe("file_not_found");
  expect(await picture(path.join("gone", "a.png"))).toBe("file_not_found");
  expect(fs.readdirSync(dir)).toEqual([]);

  expect(await plan("a.pdf")).toBe("ok");
  expect(await picture("a.png")).toBe("ok");
  expect(fs.readdirSync(dir).sort()).toEqual(["a.pdf", "a.png"]);
  fs.rmSync(dir, { recursive: true });
});
