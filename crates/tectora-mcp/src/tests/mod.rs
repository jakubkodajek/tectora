//! The MCP server's tests, one file per subject, and what they share.

/// The tests of a file once more by Tectora's own core (plan
/// `own-core-switch`, gate G6): each `name` becomes a test of the module
/// `by_the_own_core` that runs it with every calculation of its thread by
/// `Engine::Own` (`calc::with_engine`), also those the server hands to a
/// thread of its own (`Server::within` for a heavy job, the library card's
/// figures; `calc::on_the_engine_of_this_thread`), so every tool answer the
/// test reads comes from the own core where it gives a roof. At least one
/// of its calculations must have been the own core's (`calc::own_runs`),
/// so a test that only ever falls back to the port does not pass for one
/// of the own core. A test that calculates no roof the own core gives (it
/// reads no roof, or only one the port path gives) is named after
/// `calculates_no_own_roof:` and must calculate none, so it moves back
/// once it does. A test of a file that is not run this way is listed with
/// its reason in [`NOT_BY_THE_OWN_CORE`];
/// [`every_test_runs_by_both_cores_or_says_why`] checks both. While the
/// port is in the repository every one of them runs by it as well, in the
/// module's test `every_one_by_the_port` ([`every_one_by_the_port`]).
macro_rules! by_the_own_core {
    ($($(#[$attr:meta])* $name:ident),* $(,)?
     $(; calculates_no_own_roof: $($(#[$none_attr:meta])* $none:ident),* $(,)?)?) => {
        pub(super) mod by_the_own_core {
            /// The tests run by the own core.
            pub(in crate::tests) const RUN: &[&str] =
                &[$(stringify!($name),)* $($(stringify!($none),)*)?];
            $(
                $(#[$attr])*
                #[test]
                fn $name() {
                    let before = tectora_core::calc::own_runs();
                    tectora_core::calc::with_engine(
                        tectora_core::calc::Engine::Own,
                        super::$name,
                    );
                    assert!(
                        tectora_core::calc::own_runs() > before,
                        "no calculation of this test was the own core's: \
                         move it to `calculates_no_own_roof`"
                    );
                }
            )*
            $($(
                $(#[$none_attr])*
                #[test]
                fn $none() {
                    let before = tectora_core::calc::own_runs();
                    tectora_core::calc::with_engine(
                        tectora_core::calc::Engine::Own,
                        super::$none,
                    );
                    assert_eq!(
                        tectora_core::calc::own_runs(),
                        before,
                        "a calculation of this test was the own core's: \
                         move it out of `calculates_no_own_roof`"
                    );
                }
            )*)?
            #[test]
            fn every_one_by_the_port() {
                let tests: &[(&str, fn())] = &[
                    $($(#[$attr])* (stringify!($name), super::$name),)*
                    $($($(#[$none_attr])* (stringify!($none), super::$none),)*)?
                ];
                crate::tests::every_one_by_the_port(tests);
            }
        }
    };
}

mod bounds;
mod check;
mod check_mode;
mod check_panel;
mod core_tools;
mod drawings;
mod editor_tools;
mod guide;
mod input;
mod material_names;
mod own_consumers;
mod parity;
mod present;
mod relay;
mod same_place;
mod session;
mod tool_coverage;
mod towers_and_arcs;

/// Tests that read or write the settings file (through
/// `TECTORA_CONFIG_DIR`) run one at a time, so one never sees the
/// other's half-written defaults.
pub(super) static SETTINGS_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Runs each of `tests` by the port and names every one that fails.
fn every_one_by_the_port(tests: &[(&str, fn())]) {
    let by_the_port = |test: fn()| {
        std::panic::catch_unwind(|| {
            tectora_core::calc::with_engine(tectora_core::calc::Engine::Port, test)
        })
    };
    let failed: Vec<&str> = (tests.iter())
        .filter(|(_, test)| by_the_port(*test).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "by the port: {}", failed.join(", "));
}

/// Whether the running test is its run by Tectora's own core: a test whose
/// input only one core refuses, or books its way, asks it and gives the own
/// core an input and a figure of its own.
fn by_the_own_core_now() -> bool {
    tectora_core::calc::current_engine() == tectora_core::calc::Engine::Own
}

/// The tests not run once more by the own core, `file::test`, with why.
const NOT_BY_THE_OWN_CORE: &[(&str, &str)] = &[
    (
        "bounds::a_heavy_job_is_over_the_work_bound_by_both_cores",
        "names both cores itself",
    ),
    // What the port path answers where DACAD's core stops or books a
    // roof its way: the own core gives a sound roof there, so the error,
    // the departure or the warning the test reads is not on its result.
    (
        "core_tools::calc_names_merged_planes_and_wing_joined_with_edges",
        "the departures above the port (DEP-003); the own core needs none",
    ),
    (
        "own_consumers::every_tool_that_reads_a_result_shows_the_figures_of_an_own_roof",
        "is by the own core already",
    ),
    (
        "own_consumers::every_tool_that_reads_a_result_shows_the_figures_of_every_known_job_by_the_own_core",
        "is by the own core already",
    ),
    (
        "own_consumers::a_heavy_job_and_its_library_card_follow_the_engine_of_the_calling_thread",
        "compares the shipping engine with the own core itself",
    ),
    (
        "own_consumers::the_tools_follow_the_engine_of_their_thread",
        "compares the shipping engine with the own core itself",
    ),
];

/// The files of the tests, their source and the tests they run by the own
/// core.
fn files() -> Vec<(&'static str, &'static str, &'static [&'static str])> {
    vec![
        (
            "bounds",
            include_str!("bounds.rs"),
            bounds::by_the_own_core::RUN,
        ),
        (
            "check",
            include_str!("check.rs"),
            check::by_the_own_core::RUN,
        ),
        (
            "check_mode",
            include_str!("check_mode.rs"),
            check_mode::by_the_own_core::RUN,
        ),
        (
            "check_panel",
            include_str!("check_panel.rs"),
            check_panel::by_the_own_core::RUN,
        ),
        (
            "core_tools",
            include_str!("core_tools.rs"),
            core_tools::by_the_own_core::RUN,
        ),
        (
            "drawings",
            include_str!("drawings.rs"),
            drawings::by_the_own_core::RUN,
        ),
        (
            "editor_tools",
            include_str!("editor_tools.rs"),
            editor_tools::by_the_own_core::RUN,
        ),
        (
            "guide",
            include_str!("guide.rs"),
            guide::by_the_own_core::RUN,
        ),
        (
            "input",
            include_str!("input.rs"),
            input::by_the_own_core::RUN,
        ),
        (
            "material_names",
            include_str!("material_names.rs"),
            material_names::by_the_own_core::RUN,
        ),
        ("own_consumers", include_str!("own_consumers.rs"), &[]),
        (
            "parity",
            include_str!("parity.rs"),
            parity::by_the_own_core::RUN,
        ),
        (
            "present",
            include_str!("present.rs"),
            present::by_the_own_core::RUN,
        ),
        (
            "relay",
            include_str!("relay.rs"),
            relay::by_the_own_core::RUN,
        ),
        (
            "same_place",
            include_str!("same_place.rs"),
            same_place::by_the_own_core::RUN,
        ),
        (
            "session",
            include_str!("session.rs"),
            session::by_the_own_core::RUN,
        ),
        (
            "tool_coverage",
            include_str!("tool_coverage.rs"),
            tool_coverage::by_the_own_core::RUN,
        ),
        (
            "towers_and_arcs",
            include_str!("towers_and_arcs.rs"),
            towers_and_arcs::by_the_own_core::RUN,
        ),
    ]
}

/// The rest of `line` after its `fn ` when it declares a function, with
/// any visibility (`pub`, `pub(crate)`, `pub(super)`, `pub(in ..)`) and
/// `async` before it.
fn fn_name(line: &str) -> Option<&str> {
    let mut rest = line.trim_start();
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.trim_start();
        if rest.starts_with('(') {
            rest = rest[rest.find(')')? + 1..].trim_start();
        }
    }
    if let Some(r) = rest.strip_prefix("async ") {
        rest = r.trim_start();
    }
    rest.strip_prefix("fn ")
}

/// The `#[test]` functions a file's source declares.
fn test_names(source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != "#[test]" {
            continue;
        }
        let name = lines[i + 1..].iter().take(4).find_map(|l| {
            let rest = fn_name(l)?;
            Some(rest[..rest.find('(')?].trim().to_string())
        });
        out.extend(name);
    }
    out
}

/// Every test of every file of the MCP tests runs by the own core too or
/// is listed in [`NOT_BY_THE_OWN_CORE`] with its reason; no test is in
/// both, and every name is a test of its file. A file left out of
/// [`files`] fails too: its module is counted against this directory.
/// [`test_names`] sees a test declared with any visibility or `async`.
#[test]
fn test_names_sees_every_way_to_declare_a_test() {
    let source = "#[test]\nfn a() {}\n#[test]\npub fn b() {}\n#[test]\npub(crate) fn c() {}\n\
                  #[test]\npub(super) fn d() {}\n#[test]\nasync fn e() {}\n\
                  #[test]\n#[should_panic]\npub(in crate::tests) fn f() {}\n";
    assert_eq!(test_names(source), ["a", "b", "c", "d", "e", "f"]);
}

#[test]
fn every_test_runs_by_both_cores_or_says_why() {
    let mut bad = Vec::new();
    let files = files();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|x| x == "rs")
            && stem != "mod"
            && !files.iter().any(|f| f.0 == stem)
        {
            bad.push(format!("{stem}.rs: not in `files`"));
        }
    }
    for (file, source, run) in &files {
        let all = test_names(source);
        let not: Vec<&str> = NOT_BY_THE_OWN_CORE
            .iter()
            .filter_map(|(n, _)| n.strip_prefix(&format!("{file}::")))
            .collect();
        for n in &all {
            let listed = run.contains(&n.as_str()) as u8 + not.contains(&n.as_str()) as u8;
            if listed != 1 {
                bad.push(format!(
                    "{file}::{n}: run by the own core and listed as not, or neither"
                ));
            }
        }
        for n in run.iter().chain(&not) {
            if !all.iter().any(|m| m == n) {
                bad.push(format!("{file}::{n}: no such test"));
            }
        }
    }
    for (n, why) in NOT_BY_THE_OWN_CORE {
        if why.trim().is_empty() {
            bad.push(format!("{n}: no reason given"));
        }
        if !files.iter().any(|f| n.starts_with(&format!("{}::", f.0))) {
            bad.push(format!("{n}: no such file"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
