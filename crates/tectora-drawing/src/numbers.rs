//! The numbers written on a sheet, for telling dimensions from other lines.

use crate::TextItem;

/// Width of a digit in cap heights (0.556 em of a cap height of 0.7 em).
const DIGIT_WIDTH: f64 = 0.8;
/// Most characters of a dimension's text.
const MAX_CHARS: usize = 12;

/// Where a text stands on the sheet.
#[derive(Clone, Debug)]
pub(crate) struct Label {
    /// The middle of the text, mm.
    pub(crate) mid: [f64; 2],
    pub(crate) angle_deg: f64,
    /// Half its length and half its height, mm.
    pub(crate) half: [f64; 2],
}

/// A number that can be the length of a dimension.
#[derive(Clone, Debug)]
pub(crate) struct Number {
    pub(crate) value: f64,
    /// The middle of the text on the sheet, mm.
    pub(crate) mid: [f64; 2],
    pub(crate) angle_deg: f64,
    /// Half its length and half its height, mm.
    pub(crate) half: [f64; 2],
    /// The size of a thing, as `78/118`: a window's label is written like the
    /// dimensions of an opening.
    pub(crate) is_size: bool,
    /// Its text among the labels.
    pub(crate) label: usize,
}

/// Fewest numbers that look like lengths on a sheet whose dimensions have
/// their numbers in the text layer.
const MIN_LENGTHS: usize = 3;

/// Whether `numbers` are those of a sheet with its dimensions written as
/// text: a page number or two are not.
pub(crate) fn are_lengths(numbers: &[Number]) -> bool {
    let like_one = |n: &&Number| n.value >= 100.0 || n.value.fract() != 0.0;
    numbers.iter().filter(like_one).count() >= MIN_LENGTHS
}

/// Where each of `texts` stands, without those of no size.
pub(crate) fn labels(texts: &[TextItem]) -> Vec<(Label, &str)> {
    let placed = texts.iter().filter_map(|t| {
        let (s, c) = t.angle_deg.to_radians().sin_cos();
        // `end` is where the last glyph starts.
        let run = (t.end[0] - t.at[0]) * c + (t.end[1] - t.at[1]) * s;
        let half = [(run + DIGIT_WIDTH * t.size) / 2.0, t.size / 2.0];
        let mid = [
            t.at[0] + half[0] * c + half[1] * s,
            t.at[1] + half[0] * s - half[1] * c,
        ];
        let is_number = half.iter().chain(&mid).all(|v| v.is_finite());
        let fits = is_number && half[0] > 0.0 && half[1] > 0.0;
        fits.then(|| {
            (
                Label {
                    mid,
                    angle_deg: t.angle_deg,
                    half,
                },
                t.text.as_str(),
            )
        })
    });
    placed.collect()
}

/// The dimension numbers among `labels`.
pub(crate) fn numbers(labels: &[(Label, &str)]) -> Vec<Number> {
    let number = |(i, (l, text)): (usize, &(Label, &str))| {
        Some(Number {
            value: value(text)?,
            mid: l.mid,
            angle_deg: l.angle_deg,
            half: l.half,
            is_size: text.contains('/'),
            label: i,
        })
    };
    labels.iter().enumerate().filter_map(number).collect()
}

/// The length a dimension's text gives, in whatever unit: `12 000`, `3,25`,
/// `1.20 m`, `(85)`, `90/210`. Levels (`+3,000`), scales, angles, areas and
/// words are none.
fn value(text: &str) -> Option<f64> {
    if text.chars().count() > MAX_CHARS {
        return None;
    }
    let text = text.trim().trim_start_matches('(').trim_end_matches(')');
    let text = text.split('/').next()?.trim();
    let text = ["mm", "cm", "m"]
        .iter()
        .find_map(|unit| text.strip_suffix(unit))
        .unwrap_or(text);
    let digits: String = (text.chars())
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let plain = digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    let value: f64 = digits.parse().ok().filter(|_| plain)?;
    (value > 0.0 && value.is_finite()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn only_a_length_is_the_number_of_a_dimension() {
        for (text, want) in [
            ("12 000", 12000.0),
            ("3,25", 3.25),
            ("1.20 m", 1.2),
            ("(85)", 85.0),
            ("90/210", 90.0),
            ("1500 mm", 1500.0),
        ] {
            assert_eq!(value(text), Some(want), "{text}");
        }
        for text in [
            "",
            "0",
            "+3,000",
            "±0",
            "1:100",
            "30°",
            "12,5 m²",
            "OKAP",
            "R 50",
            "5-6",
            "1.2.3",
            "1234567890123",
        ] {
            assert_eq!(value(text), None, "{text}");
        }
    }
}
