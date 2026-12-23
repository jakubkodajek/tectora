//! The unit tests of this crate by both cores (plan `own-core-switch`). The
//! usual run is by the engine that ships, Tectora's own core. The suites in
//! `tests/` run each of their tests by the port as well
//! (`every_one_by_the_port`); a unit test is private to its module, so here
//! the test binary runs itself with [`ENGINE_VAR`] set and every calculation
//! that names no engine is the port's.

/// The environment variable a run of the unit tests by the port sets to
/// `port`. Only this crate's test build reads it (`calc::default_engine`):
/// `TECTORA_TEST_ENGINE=port cargo test -p tectora-core --lib <test>` runs
/// one test by it.
pub(super) const ENGINE_VAR: &str = "TECTORA_TEST_ENGINE";

/// The unit tests that do not hold by the own core, each with the reason:
/// they name the port themselves.
const NOT_BY_THE_OWN_CORE: &[(&str, &str)] = &[
    (
        "export::tests::a_chimney_and_a_window_on_one_face_are_numbered_as_dacad_numbers_them",
        "GEO-009, open: a window that lies partly in a chimney; the own core deducts what lies on the face (MODEL-019), the list books the window whole and leaves the rest of the face's deductions to the chimney's row (0.69 for 0.78 m2)",
    ),
    (
        "export::tests::the_plan_sheet_shows_windows_and_chimneys_as_dacads_plan_does",
        "GEO-009, open: the plan sheet with the same window partly in a chimney, whose row reads 0.69 m2 for the 0.78 m2 it cuts (MODEL-019)",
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
        "store::tests::summary::a_slow_job_is_over_the_work_bound_by_both_cores",
        "names both cores itself, so a second run is the same run",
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
            .env(ENGINE_VAR, "port")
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
    let left_out = ["calc::own_unit_tests::every_unit_test_runs_by_the_own_core_or_says_why"];
    let port = tests
        .iter()
        .copied()
        .filter(|t| THE_PORT_ITSELF.iter().any(|m| t.starts_with(m)));
    for t in left_out.into_iter().chain(port) {
        args.extend(["--skip", t]);
    }
    let out = run(&args);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "by the port:\n{}",
        &text[text.find("\nfailures:").unwrap_or(0)..]
    );
    // The run did ask for the port.
    assert!(text.contains("test calc::own_unit_tests::the_run_asks_for_the_own_core ... ok"));
}

/// In the run above every calculation that names no engine is the port's; in
/// the usual run the shipping engine's.
#[test]
fn the_run_asks_for_the_own_core() {
    let p = crate::examples::find("hip").unwrap().project();
    let want = match std::env::var_os(ENGINE_VAR) {
        Some(_) => super::Engine::Port,
        None => super::DEFAULT_ENGINE,
    };
    assert_eq!(super::generate_project(&p)[0].calculated_by, want);
}
