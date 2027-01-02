//! Whether a PDF file ends as one must.
//!
//! The PDF library repairs a file without a readable cross-reference table
//! from the objects it still finds and does not say so. A file that was cut
//! off (a broken download, a full disk) is told here from its last bytes.

/// Whether the file stops before its end: nothing marks an end (`startxref`
/// or `%%EOF`), more objects begin after the last mark (the end of the first
/// part of a file made for the web, or of an older version), or the last
/// `startxref` names no cross-reference and no `%%EOF` follows. Other bytes
/// after `%%EOF` are common in good files and are no sign of it.
pub(crate) fn is_cut_off(bytes: &[u8]) -> bool {
    let eof = rfind(bytes, b"%%EOF");
    let xref = rfind(bytes, b"startxref");
    let Some(end) = eof.max(xref) else {
        return true;
    };
    if has_object(&bytes[end..]) {
        return true;
    }
    eof < xref && !xref.is_some_and(|at| names_a_xref(bytes, at + b"startxref".len()))
}

fn rfind(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).rposition(|w| w == what)
}

/// Whether an object begins in `bytes`: `12 0 obj`.
fn has_object(bytes: &[u8]) -> bool {
    bytes
        .windows(3)
        .enumerate()
        .any(|(i, w)| w == b"obj" && ends_with_two_numbers(&bytes[..i]))
}

fn ends_with_two_numbers(bytes: &[u8]) -> bool {
    let mut rest = bytes;
    for _ in 0..2 {
        let gap = rest.trim_ascii_end();
        let digits = gap.iter().rev().take_while(|b| b.is_ascii_digit()).count();
        if gap.len() == rest.len() || digits == 0 {
            return false;
        }
        rest = &gap[..gap.len() - digits];
    }
    true
}

/// Whether the number at `at` is the place of a cross-reference table or
/// stream.
fn names_a_xref(bytes: &[u8], at: usize) -> bool {
    let number = bytes[at..].trim_ascii_start();
    let digits = number.iter().take_while(|b| b.is_ascii_digit()).count();
    let place = std::str::from_utf8(&number[..digits])
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| bytes.get(n..at));
    let Some(table) = place.map(<[u8]>::trim_ascii_start) else {
        return false;
    };
    // A stream is an object: `12 0 obj`.
    let head = table
        .iter()
        .take_while(|b| !b.is_ascii_alphabetic())
        .count();
    table.starts_with(b"xref")
        || table[head..].starts_with(b"obj") && ends_with_two_numbers(&table[..head])
}
