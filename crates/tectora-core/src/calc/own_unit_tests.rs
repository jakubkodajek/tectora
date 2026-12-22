//! The unit tests of this crate once more by Tectora's own core (plan
//! `own-core-switch` step A4). The suites in `tests/` name each test they
//! run again (`by_the_own_core!`); a unit test is private to its module, so
//! here the test binary runs itself with [`ENGINE_VAR`] set and every
//! calculation that names no engine is the own core's.

/// The environment variable a run of the unit tests by the own core sets
/// to `own`. Only this crate's test build reads it (`calc::default_engine`):
/// `TECTORA_TEST_ENGINE=own cargo test -p tectora-core --lib <test>` runs
/// one test by it.
pub(super) const ENGINE_VAR: &str = "TECTORA_TEST_ENGINE";

/// The unit tests that do not hold by the own core, each with the reason.
const NOT_BY_THE_OWN_CORE: &[(&str, &str)] = &[
    (
        "export::tests::the_list_is_terrans_dacad_list",
        "the list export (kept as it is in this step): it writes the faces in the order the roof gives them, and the own core gives a wall's face elsewhere than the port; the wall area is 180.000 for the port's 180.001",
    ),
    (
        "export::tests::a_chimney_and_a_window_on_one_face_are_numbered_as_dacad_numbers_them",
        "the list export: DACAD's order of the faces, and a window that lies partly in a chimney; the own core deducts what lies on the face (MODEL-019), the list books the window whole and takes the difference off the chimney's row (0.69 for 0.78 m2)",
    ),
    (
        "export::tests::the_plan_sheet_shows_windows_and_chimneys_as_dacads_plan_does",
        "the plan sheet: the same window partly in a chimney, whose row reads 0.69 m2 for the 0.78 m2 it cuts (MODEL-019)",
    ),
    (
        "export::tests::the_sheet_foot_names_the_line_codes_it_lists",
        "the test names seven line codes; the own core's roof of the same job has one more, which the test has no name for",
    ),
    (
        "export::tests::sheet_metal_is_not_counted_as_tiles",
        "the list export rounds areas to single precision, as DACAD's files do: 1e-9 m2 between the list and the roof holds only for the port's areas",
    ),
    (
        "model::tests::an_outline_touching_itself_at_one_corner_is_no_overlap",
        "the own core refuses walls that touch each other in one corner (reason `input`); the outline check lets them pass, so this waits for the kernel or for a decision",
    ),
    (
        "openings::tests::non_convex_chimney_leaves_no_roof",
        "DACAD's refusal of a chimney that is not convex (`dacad_convex`); the own core cuts it out (MODEL-019). Goes with the port",
    ),
    (
        "store::tests::summary::the_listing_marks_a_roof_the_core_refused_as_not_calculated",
        "the job is refused by the port only (a chimney that is not convex); the_listing_marks_a_roof_no_core_gives_by_both_cores has one both refuse",
    ),
    (
        "store::tests::summary::the_listing_marks_a_job_with_one_building_without_roof_as_partly_calculated",
        "building B is refused by the port only; the_listing_marks_a_roof_no_core_gives_by_both_cores has one both refuse",
    ),
];

/// Modules without a roof by [`super::current_engine`]: the port itself.
const THE_PORT_ITSELF: &[&str] = &["dcore::", "modell::", "coresol::"];

#[test]
fn every_unit_test_runs_by_the_own_core_or_says_why() {
    if std::env::var_os(ENGINE_VAR).is_some() {
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(&exe)
            .args(args)
            .env(ENGINE_VAR, "own")
            .output()
            .unwrap()
    };
    let listed = String::from_utf8(run(&["--list"]).stdout).unwrap();
    let tests: Vec<&str> = (listed.lines())
        .filter_map(|l| l.strip_suffix(": test"))
        .collect();
    assert!(tests.len() > 500, "{} unit tests", tests.len());
    for (name, why) in NOT_BY_THE_OWN_CORE {
        assert!(tests.contains(name), "{name}: no such unit test");
        assert!(why.len() > 20, "{name}: say why");
    }
    let mut args = vec!["--exact"];
    let left_out = (NOT_BY_THE_OWN_CORE.iter().map(|(n, _)| *n))
        .chain(["calc::own_unit_tests::every_unit_test_runs_by_the_own_core_or_says_why"]);
    let port = tests
        .iter()
        .copied()
        .filter(|t| THE_PORT_ITSELF.iter().any(|m| t.starts_with(m)));
    for t in left_out.chain(port) {
        args.extend(["--skip", t]);
    }
    let out = run(&args);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "by the own core:\n{}",
        &text[text.find("\nfailures:").unwrap_or(0)..]
    );
    // The run did ask for the own core.
    assert!(text.contains("test calc::own_unit_tests::the_run_asks_for_the_own_core ... ok"));
}

/// In the run above every calculation that names no engine is the own
/// core's; in the usual run the shipping engine's.
#[test]
fn the_run_asks_for_the_own_core() {
    let p = crate::examples::find("hip").unwrap().project();
    let want = match std::env::var_os(ENGINE_VAR) {
        Some(_) => super::Engine::Own,
        None => super::DEFAULT_ENGINE,
    };
    assert_eq!(super::generate_project(&p)[0].calculated_by, want);
}
