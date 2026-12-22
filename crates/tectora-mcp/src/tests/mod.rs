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
/// [`every_test_runs_by_both_cores_or_says_why`] checks both.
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
mod session;
mod tool_coverage;
mod towers_and_arcs;

/// Tests that read or write the settings file (through
/// `TECTORA_CONFIG_DIR`) run one at a time, so one never sees the
/// other's half-written defaults.
pub(super) static SETTINGS_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The tests not run once more by the own core, `file::test`, with why.
const NOT_BY_THE_OWN_CORE: &[(&str, &str)] = &[
    // What the port path answers where DACAD's core stops or books a
    // roof its way: the own core gives a sound roof there, so the error,
    // the departure or the warning the test reads is not on its result.
    (
        "core_tools::a_write_answers_with_the_roof_warnings_and_a_doubled_outline_is_refused",
        "the port's hips outside the outline (C1_hips_outside); the own roof stays inside it",
    ),
    (
        "core_tools::calc_error_keeps_every_sentence",
        "DACAD's core stops on the shallow roof; the own core calculates it",
    ),
    (
        "core_tools::calc_names_merged_planes_and_wing_joined_with_edges",
        "the departures above the port (DEP-003); the own core needs none",
    ),
    (
        "core_tools::calc_reports_a_roof_the_calculation_refused",
        "DACAD's core leaves faces open on this hip; the own core closes them",
    ),
    (
        "core_tools::calc_reports_roofs_that_look_wrong",
        "the port's hips outside the outline (C1_hips_outside); the own roof stays inside it",
    ),
    (
        "core_tools::calc_warns_about_a_face_that_lost_more_than_it_has",
        "DACAD books a window larger than its face below zero; the own core deducts what lies on the face (MODEL-019)",
    ),
    (
        "core_tools::set_openings_names_a_window_off_the_roof_while_another_building_fails",
        "needs a building DACAD's core stops on; the own core calculates it",
    ),
    (
        "core_tools::list_projects_gives_no_area_for_a_roof_the_core_refused",
        "DACAD's core stops on the concave chimney; the own core calculates the roof",
    ),
    (
        "core_tools::line_details_filter_count_and_name_buildings_without_a_roof",
        "needs a building DACAD's core stops on; the own core calculates it",
    ),
    (
        "editor_tools::a_roof_that_cannot_be_calculated_is_not_stored_as_an_offer",
        "DACAD's core stops on the concave chimney; the own core calculates the roof",
    ),
    (
        "input::a_dormer_left_out_counts_as_off_the_roof",
        "the dormer DACAD's core stops on is left out (DEP-003); the own core calculates both",
    ),
    (
        "input::a_gable_in_line_with_an_eave_is_named",
        "DACAD's core stops on a gable in line with an eave; the own core calculates it",
    ),
    (
        "input::open_faces_beside_a_gable_in_line_name_both_walls",
        "DACAD's core stops on a gable in line with an eave; the own core calculates it",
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
    (
        "session::two_checkers_starting_at_once_get_exactly_one_check",
        "its servers run on threads it starts, which calculate by the shipping engine",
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
