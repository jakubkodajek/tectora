# Hunt ledgers

One `<run>.json` per run of the `tectora-hunt` skill (`YYYY-MM-DD-<scope>`).
Format and status rules: `.claude/skills/tectora-hunt/ledger.md`; checked by
`scripts/hunt_ledger.py` (`make spec`, CI). List what is still open in all
runs with `python3 scripts/hunt_ledger.py --open`.
