//! The plan sheet as an SVG document.

use super::*;

/// Whether an XML 1.0 document may hold `c`: neither a control character
/// other than tab, line feed and carriage return nor U+FFFE or U+FFFF, not
/// even escaped. (`char` has no surrogates, the rest of what XML forbids.)
pub(super) fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))
}

/// A text as XML content. What XML forbids is dropped, so a name with a
/// hidden control character never makes the sheet unreadable (`PROD-014`).
pub(super) fn esc_xml(s: &str) -> String {
    s.replace(|c| !xml_char(c), "")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The sheet as an SVG document (A4 landscape, white paper).
pub fn sheet_svg(shapes: &[Shape]) -> String {
    let f = |v: f64| format!("{:.2}", v);
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n<g font-family=\"Helvetica, Arial, sans-serif\" stroke-linecap=\"round\">\n",
        w = f(PAGE_W),
        h = f(PAGE_H)
    );
    for sh in shapes {
        match sh {
            Shape::Line {
                a,
                b,
                color,
                width,
                dashed,
            } => {
                let dash = if *dashed {
                    " stroke-dasharray=\"3 2\""
                } else {
                    ""
                };
                let _ = writeln!(
                    s,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-width=\"{}\"{dash}/>",
                    f(a[0]),
                    f(a[1]),
                    f(b[0]),
                    f(b[1]),
                    f(*width)
                );
            }
            Shape::Text {
                at,
                angle,
                size,
                color,
                bold,
                anchor,
                text,
            } => {
                let anchor = if *anchor < 0.25 {
                    "start"
                } else if *anchor > 0.75 {
                    "end"
                } else {
                    "middle"
                };
                let weight = if *bold { " font-weight=\"bold\"" } else { "" };
                let rot = if angle.abs() > 1e-6 {
                    format!(
                        " transform=\"rotate({} {} {})\"",
                        f(-angle),
                        f(at[0]),
                        f(at[1])
                    )
                } else {
                    String::new()
                };
                let _ = writeln!(
                    s,
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{color}\" text-anchor=\"{anchor}\"{weight}{rot}>{}</text>",
                    f(at[0]),
                    f(at[1]),
                    f(*size),
                    esc_xml(text)
                );
            }
        }
    }
    s + "</g>\n</svg>\n"
}
