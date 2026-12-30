#!/usr/bin/env python3
"""Check the ledgers of the hunt-and-fix loop (`tectora-hunt` skill).

A ledger is the only state of one hunt: `memory/hunts/<run>.json`, a JSON list
with one entry per finding. This script makes the loop's rules mechanical, so
they hold whoever (or whatever model) runs the loop:

    1. Every entry has the fields below, a known severity, decision and
       status, and a unique id within its ledger.
    2. A status moves only forward (STATUS_NEXT). An entry is never removed
       from a ledger once the base branch has it.
    3. `verified` is set only by an independent verifier: it names the
       verifier (`verified_by`) and at least one regression test (`oracle`).
    4. Every oracle test of a `fixed` or `verified` entry still exists in the
       repository, so deleting or renaming the test that guards a fixed bug
       fails the gate (the bug could come back unnoticed).
    5. `no_change`, `owner` and `other_thread` entries say why
       (`decision_text`).

Usage:
    python3 scripts/hunt_ledger.py                      # check all ledgers
    python3 scripts/hunt_ledger.py --base origin/main   # also rule 2 against the base
    python3 scripts/hunt_ledger.py --summary            # counts per ledger and status
    python3 scripts/hunt_ledger.py --open               # entries still to do, all ledgers
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEDGERS = ROOT / "memory" / "hunts"

REQUIRED = ("id", "title", "severity", "source", "repro", "decision", "status", "oracle")
SEVERITIES = {"A", "B", "C"}
DECISIONS = {"", "refuse", "warn", "refuse+warn", "fix", "no_change", "owner", "other_thread"}
STATUS_NEXT = {
    "open": {"decided", "no_change", "owner", "other_thread"},
    "decided": {"fixed", "no_change", "owner", "other_thread"},
    "fixed": {"verified", "reopened"},
    "reopened": {"fixed", "no_change", "owner"},
    "verified": {"reopened"},
    # An owner's answer turns an `owner` entry into work or closes it.
    "owner": {"decided", "no_change"},
    "no_change": set(),
    "other_thread": {"verified", "no_change"},
}
NEEDS_REASON = {"no_change", "owner", "other_thread"}
ID = re.compile(r"^[A-Z][A-Z0-9]*-[A-Z0-9-]+$")
# Where tests live: Rust test functions and Playwright / vitest titles.
TEST_ROOTS = ("crates", "app/src-tauri/src", "app/src", "app/e2e", "tests", "examples")


def show(path: Path) -> str:
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return str(path)


def load(path: Path) -> list[dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, list):
        raise ValueError(f"{show(path)}: a ledger is a JSON list of findings")
    return data


def base_copy(base: str, path: Path) -> list[dict] | None:
    rel = show(path)
    if rel.startswith("/"):
        return None
    r = subprocess.run(["git", "show", f"{base}:{rel}"], cwd=ROOT, capture_output=True, text=True)
    if r.returncode != 0:
        return None
    try:
        data = json.loads(r.stdout)
    except json.JSONDecodeError:
        return None
    return data if isinstance(data, list) else None


def test_names() -> str:
    """All test source text, to look oracle names up in."""
    chunks = []
    for top in TEST_ROOTS:
        d = ROOT / top
        if not d.exists():
            continue
        for p in d.rglob("*"):
            if p.suffix in {".rs", ".ts", ".js", ".mjs"} and "node_modules" not in p.parts and p.is_file():
                try:
                    chunks.append(p.read_text(encoding="utf-8", errors="replace"))
                except OSError:
                    pass
    return "\n".join(chunks)


def oracle_exists(name: str, corpus: str) -> bool:
    name = name.strip()
    if not name:
        return False
    # A UI test title, as written (titles may hold "/" or "::").
    if re.search(rf"""\b(test|it)\s*\(\s*[`'"]{re.escape(name)}[`'"]""", corpus):
        return True
    # A Rust test: `name`, `module::name` or `path.rs::name`. The function
    # must carry a test attribute, so a production function of the same name
    # does not stand in for a deleted test.
    short = name.split("::")[-1].strip()
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", short):
        return False
    attr = r"#\[(?:test|tokio::test|rstest|proptest|test_case[^\]]*)\]"
    return re.search(rf"{attr}(?:\s*#\[[^\]]*\])*\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+{re.escape(short)}\s*\(", corpus) is not None or (
        # proptest! blocks declare tests without an attribute.
        re.search(rf"proptest!\s*\{{[\s\S]*?\bfn\s+{re.escape(short)}\s*\(", corpus) is not None
    )


def check(path: Path, base: str | None, corpus: str) -> list[str]:
    rel = show(path)
    errors: list[str] = []
    try:
        entries = load(path)
    except (ValueError, json.JSONDecodeError) as e:
        return [f"{rel}: {e}"]
    seen: set[str] = set()
    for n, e in enumerate(entries):
        where = f"{rel}[{n}]"
        if not isinstance(e, dict):
            errors.append(f"{where}: an entry is an object")
            continue
        missing = [k for k in REQUIRED if k not in e]
        if missing:
            errors.append(f"{where}: missing {', '.join(missing)}")
            continue
        fid = e["id"]
        where = f"{rel} {fid}"
        if not isinstance(fid, str) or not ID.match(fid):
            errors.append(f"{where}: id must look like AREA-NN")
        if fid in seen:
            errors.append(f"{where}: id used twice")
        seen.add(fid)
        if e["severity"] not in SEVERITIES:
            errors.append(f"{where}: severity {e['severity']!r} is not one of A, B, C")
        if e["decision"] not in DECISIONS:
            errors.append(f"{where}: decision {e['decision']!r} unknown")
        status = e["status"]
        if status not in STATUS_NEXT:
            errors.append(f"{where}: status {status!r} unknown")
            continue
        if not isinstance(e["oracle"], list):
            errors.append(f"{where}: oracle is a list of test names")
            continue
        if status in NEEDS_REASON and not str(e.get("decision_text", "")).strip():
            errors.append(f"{where}: status {status} needs the reason in decision_text")
        if status == "verified":
            if not str(e.get("verified_by", "")).strip():
                errors.append(f"{where}: verified needs verified_by (the verifier and lens); only a verifier sets it")
            if not e["oracle"] and e["decision"] not in {"no_change", "other_thread"}:
                errors.append(f"{where}: verified needs at least one regression test in oracle")
        if status == "fixed" and not e["oracle"]:
            errors.append(f"{where}: fixed needs the regression test(s) in oracle")
        if status in {"fixed", "verified"}:
            for name in e["oracle"]:
                if not oracle_exists(str(name), corpus):
                    errors.append(f"{where}: oracle test {name!r} is not in the repository (deleted or renamed?)")
        if status == "reopened" and not str(e.get("reopened_because", "")).strip():
            errors.append(f"{where}: reopened needs reopened_because (the repro that still fails)")

    if base:
        old = base_copy(base, path)
        if old is not None:
            now = {e.get("id"): e for e in entries if isinstance(e, dict)}
            for o in old:
                if not isinstance(o, dict) or "id" not in o:
                    continue
                cur = now.get(o["id"])
                if cur is None:
                    errors.append(f"{rel} {o['id']}: removed from the ledger (entries are never removed)")
                    continue
                a, b = o.get("status"), cur.get("status")
                if a != b and b not in reachable(a):
                    errors.append(f"{rel} {o['id']}: status {a} -> {b} goes backwards")
    return errors


def reachable(status: str) -> set[str]:
    """Statuses one or more forward moves lead to from `status`."""
    seen: set[str] = set()
    todo = list(STATUS_NEXT.get(status, set()))
    while todo:
        s = todo.pop()
        if s not in seen:
            seen.add(s)
            todo.extend(STATUS_NEXT.get(s, set()))
    return seen


def gone_ledgers(base: str, present: list[Path]) -> list[str]:
    """Ledgers the base branch has that are no longer there."""
    r = subprocess.run(
        ["git", "ls-tree", "--name-only", base, "memory/hunts/"], cwd=ROOT, capture_output=True, text=True
    )
    if r.returncode != 0:
        return []
    have = {p.relative_to(ROOT).as_posix() for p in present if p.is_relative_to(ROOT)}
    return [
        f"{name}: ledger removed (ledgers and their entries are never removed)"
        for name in r.stdout.split()
        if name.endswith(".json") and name not in have
    ]


def ledgers() -> list[Path]:
    return sorted(LEDGERS.glob("*.json")) if LEDGERS.exists() else []


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base", help="git ref to check forward-only status moves against")
    ap.add_argument("--summary", action="store_true", help="counts per ledger and status")
    ap.add_argument("--open", action="store_true", help="list entries that still need work")
    ap.add_argument("files", nargs="*", type=Path, help="ledgers to check (default: memory/hunts/*.json)")
    args = ap.parse_args()
    paths = [p.resolve() for p in args.files] or ledgers()

    if args.summary or args.open:
        for p in paths:
            entries = load(p)
            if args.summary:
                counts: dict[str, int] = {}
                for e in entries:
                    counts[e.get("status", "?")] = counts.get(e.get("status", "?"), 0) + 1
                print(f"{show(p)}: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
            if args.open:
                for e in entries:
                    if e.get("status") in {"open", "decided", "fixed", "reopened", "owner"}:
                        print(f"{p.stem} {e['id']} [{e.get('severity')}/{e.get('status')}] {e.get('title')}")
        return 0

    base = args.base
    if base and subprocess.run(["git", "rev-parse", "--verify", "-q", base], cwd=ROOT, capture_output=True).returncode != 0:
        print(f"hunt_ledger.py: base {base} not found; skipping the forward-only check", file=sys.stderr)
        base = None
    corpus = test_names() if paths else ""
    errors = [err for p in paths for err in check(p, base, corpus)]
    if base and not args.files:
        errors += gone_ledgers(base, paths)
    for err in errors:
        print(f"hunt_ledger.py: {err}", file=sys.stderr)
    if errors:
        return 1
    print(f"hunt_ledger.py: {len(paths)} ledger(s) OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
