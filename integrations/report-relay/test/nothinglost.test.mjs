// The relay script never loses a report or its words without a sign: the
// regression tests of ERR-21, ERR-22 and ERR-24 (hunt 2026-12-31-whole-mcp).
// Run by `npm test` in app/ like relayscript.test.mjs, whose stubbed Google
// services `world` repeats (importing that file would run its tests here).
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { describe, expect, it } from "vitest";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const CODE = readFileSync(join(dir, "Code.gs"), "utf8");

const KEY = "relay-test-key-0123456789abcdef";
const TOKEN = "github_pat_SECRET_TOKEN_VALUE";
const ID = "0123456789abcdef0123456789abcdef";
const NAME = "tectora-report-20261128-143012-novak-dum.zip";
const REPO = "jakubkodajek/tectora-reports";

function zipB64(extra = "data") {
  return Buffer.concat([Buffer.from([0x50, 0x4b, 0x03, 0x04]), Buffer.from(extra)]).toString("base64");
}

function world(props = {}, opts = {}) {
  const properties = new Map(
    Object.entries({ KEY, FOLDER_ID: "FOLDER", GITHUB_TOKEN: TOKEN, GITHUB_REPO: REPO, ...props }),
  );
  const files = [];
  const calls = { folder: 0, fetch: [], triggers: [], repoChecks: [] };
  const github = { status: opts.githubStatus ?? 201, issue: 12, failIf: null, repoPrivate: opts.repoPrivate ?? true, repoStatus: 200 };
  const logs = { log: [], error: [], warn: [], info: [] };
  // Hooks a test sets to make Drive misbehave: (file, text) => throw.
  const hooks = { setDescription: null };
  const cache = new Map();
  let nextFile = 1;

  const makeFile = (blob, name) => {
    const f = {
      id: `FILE${nextFile++}`,
      name,
      description: "",
      bytes: blob?.bytes ?? [],
      getId() { return this.id; },
      getName() { return this.name; },
      getUrl() { return `https://drive.google.com/file/d/${this.id}/view`; },
      getSize() { return this.bytes.length; },
      setDescription(d) {
        hooks.setDescription?.(this, d);
        this.description = d;
        return this;
      },
      getDescription() { return this.description; },
      getBlob() { return { bytes: this.bytes }; },
      setName(n) { this.name = n; return this; },
    };
    files.push(f);
    return f;
  };
  const iterator = (list) => {
    let i = 0;
    return { hasNext: () => i < list.length, next: () => list[i++] };
  };
  const folder = {
    createFile(a, b, c) {
      // createFile(blob) or createFile(name, content, mime)
      if (typeof a === "string") return makeFile({ bytes: Array.from(Buffer.from(String(b))) }, a);
      return makeFile(a, a.name ?? "");
    },
    getFilesByName: (n) => iterator(files.filter((f) => f.name === n)),
    getFiles: () => iterator([...files]),
    getName: () => "Reports",
  };

  const sandbox = {
    console: {
      log: (...a) => logs.log.push(a.join(" ")),
      info: (...a) => logs.info.push(a.join(" ")),
      warn: (...a) => logs.warn.push(a.join(" ")),
      error: (...a) => logs.error.push(a.join(" ")),
    },
    Logger: { log: (...a) => logs.log.push(a.join(" ")) },
    PropertiesService: {
      getScriptProperties: () => ({
        getProperty: (k) => (properties.has(k) ? properties.get(k) : null),
        setProperty: (k, v) => void properties.set(k, String(v)),
        setProperties: (o) => Object.entries(o).forEach(([k, v]) => properties.set(k, String(v))),
        getProperties: () => Object.fromEntries(properties),
        deleteProperty: (k) => void properties.delete(k),
      }),
    },
    LockService: {
      getScriptLock: () => ({ waitLock() {}, tryLock: () => true, releaseLock() {}, hasLock: () => true }),
    },
    CacheService: {
      getScriptCache: () => ({
        get: (k) => (cache.has(k) ? cache.get(k) : null),
        put: (k, v) => void cache.set(k, String(v)),
        remove: (k) => void cache.delete(k),
      }),
    },
    ContentService: {
      MimeType: { JSON: "application/json", TEXT: "text/plain" },
      createTextOutput: (text) => ({
        text,
        getContent: () => text,
        setMimeType() { return this; },
      }),
    },
    Utilities: {
      // Google's own functions give signed bytes.
      base64Decode: (s) => Array.from(Buffer.from(s, "base64"), (b) => (b > 127 ? b - 256 : b)),
      base64Encode: (b) => Buffer.from(b).toString("base64"),
      newBlob: (bytes, mime, name) => ({ bytes, mime, name, getBytes: () => bytes, getName: () => name }),
      getUuid: () => "00000000-0000-0000-0000-000000000000",
      sleep() {},
      formatDate: (d, _tz, fmt) => (fmt.startsWith("yyyy-MM-dd") ? new Date(d).toISOString().slice(0, 10) : String(d)),
    },
    DriveApp: {
      getFolderById: (id) => {
        calls.folder++;
        if (id !== "FOLDER") throw new Error("no such folder");
        return folder;
      },
    },
    UrlFetchApp: {
      fetch: (url, o = {}) => {
        if (/^https:\/\/api\.github\.com\/repos\/[^/]+\/[^/]+$/.test(url) && String(o.method ?? "get").toLowerCase() === "get") {
          calls.repoChecks.push({ url, ...o });
          const body = { full_name: url.split("/repos/")[1], private: github.repoPrivate };
          return { getResponseCode: () => github.repoStatus, getContentText: () => JSON.stringify(body) };
        }
        calls.fetch.push({ url, ...o });
        const poisoned = github.failIf && o.payload ? github.failIf(JSON.parse(o.payload)) : false;
        const status = poisoned ? 500 : github.status;
        const body = status === 201 ? { html_url: `https://github.com/jakubkodajek/Tectora/issues/${github.issue}`, number: github.issue } : { message: "boom" };
        return { getResponseCode: () => status, getContentText: () => JSON.stringify(body) };
      },
    },
    ScriptApp: {
      getProjectTriggers: () => [],
      newTrigger: (fn) => {
        const t = { fn };
        const chain = new Proxy(t, {
          get: (target, p) => (p === "create" ? () => (calls.triggers.push(target), target) : () => chain),
        });
        return chain;
      },
      deleteTrigger() {},
    },
    Session: { getScriptTimeZone: () => "UTC" },
  };
  vm.createContext(sandbox);
  vm.runInContext(CODE, sandbox, { filename: "Code.gs" });
  return { sandbox, properties, files, calls, github, cache, logs, hooks };
}

function post(w, body, { raw = false } = {}) {
  const contents = raw ? body : JSON.stringify(body);
  const out = w.sandbox.doPost({ postData: { contents, type: "application/json" }, parameter: {} });
  return JSON.parse(out.getContent());
}

function good(over = {}) {
  return {
    v: 1,
    key: KEY,
    id: ID,
    file_name: NAME,
    size: 8,
    meta: { description: "The gable is wrong\nsecond line", app_version: "0.11.0", source: "app", reporter: "user", os: "macos", job_name: "Novák dům" },
    zip_b64: zipB64(),
    ...over,
  };
}

const ISSUE = "https://github.com/jakubkodajek/Tectora/issues/12";
const MARK = "[…cut here; the whole text is in the report file]";
const described = (description) => good({ meta: { description, source: "app" } });
const lastIssue = (w) => JSON.parse(w.calls.fetch.at(-1).payload).body;
const failDrive = () => { throw new Error("Drive quota"); };

/** The issue the sweep opens for a report that came while no token was set. */
function sweptIssue(description) {
  const w = world({ GITHUB_TOKEN: "" });
  expect(post(w, described(description))).toMatchObject({ ok: true, issue_url: null });
  w.properties.set("GITHUB_TOKEN", TOKEN);
  w.sandbox.sweep();
  expect(w.calls.fetch).toHaveLength(1);
  return lastIssue(w);
}

describe("ERR-21: a description that is cut says so", () => {
  it("marks the cut in an issue the sweep opens, within the 2000 characters of the draft", () => {
    const w = world({ GITHUB_TOKEN: "" });
    post(w, described("x".repeat(2500) + "END"));
    const draft = JSON.parse(w.files[0].description.split("\n").slice(3).join("\n"));
    expect(draft.meta.description.length).toBe(2000);
    expect(draft.meta.description.endsWith(MARK)).toBe(true);
    w.properties.set("GITHUB_TOKEN", TOKEN);
    w.sandbox.sweep();
    expect(lastIssue(w)).toContain("x " + MARK);
  });

  it("keeps a description of exactly 2000 characters whole and unmarked", () => {
    const body = sweptIssue("y".repeat(1997) + "END");
    expect(body).toContain("yEND");
    expect(body).not.toContain(MARK);
    expect(sweptIssue("y".repeat(1998) + "END")).toContain(MARK);
  });

  it("opens a direct issue with 5000 characters whole, and marks a longer one", () => {
    const whole = world();
    post(whole, described("x".repeat(4997) + "END"));
    expect(lastIssue(whole)).toContain("xEND");
    expect(lastIssue(whole)).not.toContain(MARK);
    // The app counts an emoji as one character, the script as two.
    const long = world();
    post(long, described("\u{1F3E0}".repeat(4000)));
    expect(lastIssue(long)).toContain(MARK);
  });

  it("never cuts an emoji in half", () => {
    for (const lead of ["", "a"]) {
      const body = sweptIssue(lead + "\u{1F3E0}".repeat(1500));
      expect(body).toContain(MARK);
      expect(body.isWellFormed()).toBe(true);
    }
  });
});

describe("ERR-22: a report of which neither the issue nor the draft was kept", () => {
  it("is answered with an error the app retries, and the retry gets the issue without a second file", () => {
    const w = world({ GITHUB_TOKEN: "" });
    w.hooks.setDescription = failDrive;
    // `server` is one of the codes the app keeps the report for and sends it again.
    expect(post(w, good())).toEqual({ ok: false, error: "server" });
    // Still failing: still not ok.
    expect(post(w, good())).toEqual({ ok: false, error: "server" });
    w.hooks.setDescription = null;
    w.properties.set("GITHUB_TOKEN", TOKEN);
    expect(post(w, good())).toMatchObject({ ok: true, file_id: w.files[0].id, issue_url: ISSUE });
    expect(w.files).toHaveLength(1);
    expect(w.calls.fetch).toHaveLength(1);
  });

  it("stays ok when one of the two description writes kept the draft", () => {
    for (const failing of [1, 2]) {
      const w = world({}, { githubStatus: 503 });
      let n = 0;
      w.hooks.setDescription = () => { if (++n === failing) failDrive(); };
      expect(post(w, good()), `write ${failing}`).toMatchObject({ ok: true, issue_url: null });
      w.github.status = 201;
      w.sandbox.sweep();
      expect(w.files[0].description, `write ${failing}`).toContain(`issue: ${ISSUE}`);
    }
  });

  it("stays ok on a retry when an earlier draft is on the file and writing fails now", () => {
    const w = world({}, { githubStatus: 503 });
    post(w, good());
    w.hooks.setDescription = failDrive;
    expect(post(w, good())).toMatchObject({ ok: true, issue_url: null });
  });

  it("is named and counted by the sweep, which leaves the owner's other files alone", () => {
    const w = world({ GITHUB_TOKEN: "" });
    w.hooks.setDescription = failDrive;
    post(w, good());
    w.hooks.setDescription = null;
    w.sandbox.DriveApp.getFolderById("FOLDER").createFile("notes.txt", "mine", "text/plain");
    w.logs.error.length = 0;
    w.sandbox.sweep();
    expect(w.logs.log.at(-1)).toBe("sweep: opened 0, failed 0, skipped 0, without a draft 1");
    expect(w.logs.error.join("\n")).toContain(ID);
    expect(w.logs.error.join("\n")).not.toContain("notes.txt");
    // The note that finds the file for the app's retry is kept.
    expect(w.properties.get(`F_${ID}`)).toBe(w.files[0].id);
  });

  it("gets its issue address from the sweep when the issue was opened and only the writes failed", () => {
    const w = world();
    w.hooks.setDescription = failDrive;
    expect(post(w, good())).toMatchObject({ ok: true, issue_url: ISSUE });
    w.hooks.setDescription = null;
    w.sandbox.sweep();
    expect(w.files[0].description).toContain(`issue: ${ISSUE}`);
    expect(w.calls.fetch).toHaveLength(1);
    expect([...w.properties.keys()].filter((k) => /^[FU]_/.test(k))).toEqual([]);
  });
});

describe("ERR-24: an upload that lost bytes", () => {
  const zip = Buffer.concat([Buffer.from([0x50, 0x4b, 3, 4]), Buffer.alloc(3000, 7)]).toString("base64");

  it("is refused and nothing is stored", () => {
    for (const over of [{ size: 3004, zip_b64: zip.slice(0, 1000) }, { size: 9 }, { size: 999999 }]) {
      const w = world();
      expect(post(w, good(over)), String(over.size)).toEqual({ ok: false, error: "bad_request" });
      expect(w.files).toHaveLength(0);
      expect(w.calls.fetch).toHaveLength(0);
    }
  });

  it("is told by its size only: the whole upload and one without a size are taken", () => {
    expect(post(world(), good({ size: 3004, zip_b64: zip }))).toMatchObject({ ok: true });
    expect(post(world(), good({ size: undefined }))).toMatchObject({ ok: true });
  });
});
