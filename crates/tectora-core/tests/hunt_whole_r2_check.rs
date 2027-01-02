//! Round 2 of hunt 2026-12-31-whole-mcp, package check: the answers of a
//! finished check and the refusals of the evidence.

use tectora_core::checksession::{
    AnswerResult, CHECKLIST, CheckFile, ChecklistAnswer, ChecklistItem, Counted, FinishInput,
    Reread,
};
use tectora_core::edit::evidence::{EvidenceInput, set_evidence};
use tectora_core::examples;
use tectora_core::model::Project;

fn job(evidence: serde_json::Value) -> Result<Project, String> {
    let mut p = examples::find("gable").unwrap().project();
    let input: EvidenceInput = serde_json::from_value(evidence).unwrap();
    set_evidence(&mut p, &input).map(|()| p)
}

fn reread(id: u32, value: Option<f64>) -> Reread {
    Reread {
        id,
        value,
        text: String::new(),
        cannot_read: value.is_none(),
        note: "looked".into(),
    }
}

fn answers(readings: Vec<Reread>) -> FinishInput {
    let checklist = CHECKLIST
        .into_iter()
        .map(|item| ChecklistAnswer {
            item,
            result: AnswerResult::Ok,
            note: "sheet 1".into(),
            sheet: None,
            dimensions: Vec::new(),
            counted: (item == ChecklistItem::Counts).then_some(Counted {
                dormers: 0,
                windows: 0,
                chimneys: 0,
            }),
        })
        .collect();
    FinishInput {
        summary: "done".into(),
        checklist,
        readings,
        rechecked: Vec::new(),
    }
}

fn started() -> (CheckFile, String) {
    let mut f = CheckFile::default();
    let (none, actor) = (String::new(), "Claude (check)");
    let open = f
        .start("job", 1_000, actor, "check", none.clone(), none)
        .unwrap();
    (f, open.check_id)
}

#[test]
fn a_reading_answered_twice_is_refused_and_the_check_stays_open() {
    let p = job(serde_json::json!({ "readings": [
        { "id": 7, "kind": "roof_area", "value": 100.0 },
        { "id": 9, "kind": "roof_area", "value": 100.0 }] }))
    .unwrap();
    let (mut f, id) = started();
    let before = f.clone();
    let good = vec![reread(7, Some(100.0)), reread(9, None)];
    for (again, named) in [
        (vec![reread(7, None)], "reading 7 more"),
        (vec![reread(7, Some(100.0))], "reading 7 more"),
        (vec![reread(9, Some(100.0))], "reading 9 more"),
        (vec![reread(9, None), reread(7, None)], "reading 7, 9 more"),
    ] {
        let twice = [good.clone(), again].concat();
        let e = f.finish(2_000, &id, answers(twice), &p, false).unwrap_err();
        assert_eq!(e.code, "checklist_mismatch");
        let says = format!("`readings` answers {named} than once");
        assert!(e.detail.contains(&says), "{e}");
        assert_eq!(f, before, "nothing finished");
    }
    assert!(f.finish(3_000, &id, answers(good), &p, false).is_ok());
}

#[test]
fn a_sheet_past_the_evidence_is_refused_with_its_item() {
    let p = job(serde_json::json!({})).unwrap();
    let (mut f, id) = started();
    let mut input = answers(Vec::new());
    input.checklist[1].sheet = Some(77);
    let e = f.finish(2_000, &id, input, &p, false).unwrap_err();
    assert_eq!(e.code, "out_of_range");
    assert!(e.detail.contains("`checklist.outline.sheet`"), "{e}");
}

#[test]
fn a_refused_number_of_the_evidence_is_printed_short() {
    let at = |k: &str, v: serde_json::Value| {
        let mut r = serde_json::json!({ "kind": "roof_area", "value": 100.0 });
        r[k] = v;
        serde_json::json!({ "readings": [r] })
    };
    let sheet = serde_json::json!({ "sheets": [
        { "file": "a.pdf", "role": "plan", "scale": 1e-300 }] });
    for (input, says) in [
        (at("value", 1e308.into()), "value 1e308 is out of range"),
        (at("value", (-1e308).into()), "value -1e308 is out of range"),
        (at("value", 2e5.into()), "value 200000 is out of range"),
        (at("value", (-1e-300).into()), "a roof_area of -1e-300 "),
        (at("pitch_deg", 1e308.into()), "pitch_deg 1e308 is out"),
        (at("pitch_deg", 90.5.into()), "pitch_deg 90.5 is out"),
        (
            at("at_sheet_mm", vec![1e308, 2.5].into()),
            "[1e308, 2.5] is out",
        ),
        (sheet, "scale 1e-300 is out of range"),
    ] {
        let e = job(input).unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
        assert!(e.ends_with("(out_of_range)"), "{e}");
    }
}
