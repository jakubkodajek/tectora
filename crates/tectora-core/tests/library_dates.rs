//! The days a library search takes (hunt 2026-12-31 SES-14, TEST-15),
//! through `library::search`, which MCP `list_projects` calls.

use tectora_core::library::{Query, search};

#[test]
fn a_search_from_or_to_a_day_that_does_not_exist_is_refused() {
    let ask = |from: Option<&str>, to: Option<&str>| {
        search(
            Vec::new(),
            &Query {
                modified_from: from.map(str::to_string),
                modified_to: to.map(str::to_string),
                ..Default::default()
            },
        )
        .map(|l| l.len())
    };
    for day in ["2026-02-29", "2026-02-30", "2026-04-31", "2100-02-29"] {
        let refused = Err(format!("invalid date `{day}`, expected YYYY-MM-DD"));
        assert_eq!(ask(Some(day), None), refused);
        assert_eq!(ask(None, Some(day)), refused);
    }
    assert_eq!(ask(Some("2028-02-29"), Some("2028-02-29")), Ok(0));
}
