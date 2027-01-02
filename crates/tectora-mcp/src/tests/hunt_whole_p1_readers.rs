//! Hunt 2026-12-31, package args-server: the argument readers of `args.rs`
//! that every tool uses, on their own.

use serde_json::{Value, json};

use crate::args::*;

/// PAR-008: a number without a fraction is whole, however it is written.
#[test]
fn a_whole_number_is_read_within_its_bounds() {
    let get = |v: Value| whole::<u32>("copies", &v, 0, 50);
    assert_eq!(
        (get(json!(3)), get(json!(3.0)), get(json!(-0.0))),
        (Ok(3), Ok(3), Ok(0))
    );
    for (v, says) in [
        (json!(1.5), "`copies` must be a whole number, not 1.5"),
        (json!("3"), "`copies` must be a whole number, not \"3\""),
        (json!(true), "`copies` must be a whole number, not true"),
        (json!(-1), "`copies` must be a whole number from 0, not -1"),
        (
            json!(-1.0),
            "`copies` must be a whole number from 0, not -1.0",
        ),
        (json!(51), "`copies` must be at most 50, not 51"),
        (
            json!(u64::MAX),
            "`copies` must be at most 50, not 18446744073709551615",
        ),
    ] {
        assert_eq!(get(v).unwrap_err(), says);
    }
    assert!(
        get(json!(1e300))
            .unwrap_err()
            .starts_with("`copies` must be at most 50, not 1e")
    );
    let args = json!({ "a": u64::MAX, "b": -90.0, "c": null });
    assert_eq!(whole_req::<u64>(&args, "a", 0, u64::MAX), Ok(u64::MAX));
    assert_eq!(whole_arg::<i64>(&args, "b", -90, 90), Ok(Some(-90)));
    assert_eq!(whole_arg::<i64>(&args, "c", -90, 90), Ok(None));
    assert_eq!(
        whole_req::<u64>(&args, "c", 0, 9).unwrap_err(),
        "missing argument `c`"
    );
}

/// An index says what it counts; a list names the place of a bad one.
#[test]
fn an_index_says_what_it_counts() {
    let args = json!({ "index": -1, "walls": [0, 2.0], "bad": [0, 1.5], "no": 3 });
    let e = index_req(&args, "index", "a tower index").unwrap_err();
    assert_eq!(e, "`index` must be a tower index from 0, not -1");
    let list = |k: &str| index_list(&args, k, "a wall index");
    assert_eq!(list("walls"), Ok(Some(vec![0, 2])));
    assert_eq!(list("none"), Ok(None));
    assert_eq!(
        list("bad").unwrap_err(),
        "`bad[1]` must be a whole number, not 1.5"
    );
    assert_eq!(
        list("no").unwrap_err(),
        "`no` must be a list of whole numbers, not 3"
    );
    assert!(
        edge_index(&json!({ "index": 0 }), "index", 0).is_err(),
        "no walls"
    );
}

/// PAR-007, PAR-009: null counts as left out, and what is left out is named.
#[test]
fn a_required_argument_that_is_null_is_missing() {
    let args = json!({ "a": null, "b": 0 });
    assert!(given(&args, "a").is_none() && given(&args, "b").is_some());
    assert!(given(&Value::Null, "a").is_none());
    assert_eq!(require(&args, &["b"]), Ok(()));
    assert_eq!(
        require(&args, &["b", "a"]).unwrap_err(),
        "missing argument `a`"
    );
    assert_eq!(req_f64(&args, "a").unwrap_err(), "missing argument `a`");
    assert_eq!(req::<bool>(&args, "c").unwrap_err(), "missing argument `c`");
}

/// The reader of any type takes 2.0 for 2 and refuses in the client's words.
#[test]
fn a_value_of_another_type_is_refused_without_the_readers_words() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(rename_all = "snake_case")]
    enum Kind {
        Round,
    }
    let args = json!({ "n": 2.0, "list": [1.0], "k": "round", "minus": -1, "part": 1.5,
        "bad": [0, -1], "text": 5, "other": "square" });
    assert_eq!(opt::<u32>(&args, "n"), Ok(Some(2)));
    assert_eq!(opt::<Vec<usize>>(&args, "list"), Ok(Some(vec![1])));
    assert_eq!(opt::<Kind>(&args, "k"), Ok(Some(Kind::Round)));
    assert_eq!(opt::<f64>(&args, "part"), Ok(Some(1.5)));
    let says = |e: Option<String>, want: &str| assert_eq!(e.unwrap(), want);
    says(
        opt::<usize>(&args, "minus").err(),
        "`minus` must be a whole number from 0, not -1",
    );
    says(
        opt::<u32>(&args, "part").err(),
        "`part` must be a whole number, not 1.5",
    );
    says(
        opt::<Vec<usize>>(&args, "bad").err(),
        "`bad[1]` must be a whole number from 0, not -1",
    );
    says(
        opt::<bool>(&args, "n").err(),
        "`n` must be true or false, not 2.0",
    );
    says(
        opt::<String>(&args, "text").err(),
        "`text` must be a string, not 5",
    );
    says(
        opt::<Vec<String>>(&args, "list").err(),
        "`list` must be a list of strings, not [1.0]",
    );
    let e = opt::<Kind>(&args, "other").unwrap_err();
    assert!(e.contains("square") && e.contains("round"), "{e}");
    let e = opt::<Kind>(&args, "text").unwrap_err();
    assert!(e.starts_with("`text`") && !e.contains("enum"), "{e}");
}

#[test]
fn a_document_is_read_without_nulls_and_with_whole_numbers() {
    let v = json!({ "limit": 2.0, "x": 0.5, "sort": null, "in": [{ "a": null, "b": 1.0 }] });
    let want = json!({ "limit": 2, "x": 0.5, "in": [{ "b": 1 }] });
    assert_eq!(without_nulls(&whole_numbers(&v)), want);
}

/// A point is two numbers, and a huge one is refused with its place.
#[test]
fn a_point_is_two_numbers_in_range() {
    let args = json!({ "a": [1, 2.5], "b": [6], "c": [null, 1], "d": [0, 1e300] });
    let p = point(&args, "a").unwrap().unwrap();
    assert_eq!((p.x, p.y), (1.0, 2.5));
    for k in ["b", "c"] {
        let e = point(&args, k).unwrap_err();
        assert_eq!(e, format!("`{k}` must be [x, y]: two numbers"));
    }
    let e = point(&args, "d").unwrap_err();
    assert!(e.starts_with("`d[1]` is out of range"), "{e}");
}

/// ERR-17, CUT-07: which object of the list, and what it is.
#[test]
fn a_bad_outline_names_its_object_and_place() {
    let two = json!({ "corners": [[0, 0], [1, 0]] });
    let e = |c: &Value| {
        at_item(
            "chimneys",
            1,
            footprint(c, "corners", "a chimney").unwrap_err(),
        )
    };
    assert_eq!(e(&two), "`chimneys[1]`: a chimney needs at least 3 corners");
    assert_eq!(e(&json!({})), "`chimneys[1]`: missing argument `corners`");
}

/// PAR-010: what the kind does not use is named in the answer.
#[test]
fn unused_arguments_are_named_in_the_answer() {
    let args = json!({ "depth": 1, "sides": 0, "pitch_deg": null, "width": 2 });
    let unused = not_used(&args, "", &["depth", "sides", "pitch_deg", "height"]);
    assert_eq!(unused, ["depth", "sides"]);
    let mut out = json!({ "saved": true, "note": "Saved." });
    not_used_into(&mut out, &[], "a window");
    assert_eq!(out, json!({ "saved": true, "note": "Saved." }));
    not_used_into(&mut out, &unused, "a window");
    assert_eq!(out["not_used"], json!(["depth", "sides"]));
    let note = "Saved. Not used: `depth`, `sides` are not used by a window.";
    assert_eq!(out["note"], note);
    // A second object of the same call adds its own.
    let more = not_used(&args, "tiers[2]", &["depth"]);
    not_used_into(&mut out, &more, "a cone");
    assert_eq!(out["not_used"], json!(["depth", "sides", "tiers[2].depth"]));

    let mut same = json!({ "saved": false, "note": "Nothing changed: the job already has these values, so nothing was saved." });
    not_used_into(&mut same, &unused[..1], "a window");
    let note = same["note"].as_str().unwrap();
    assert!(
        note.starts_with("Nothing changed: `depth` is not used by a window"),
        "{note}"
    );
    assert!(!note.contains("already has these values"), "{note}");
}
