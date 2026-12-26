//! The random plain roofs of `MODEL-016`'s second oracle: rectangles with
//! eaves, gables and two pitches, L and T houses with hips, gambrels.

use super::*;
use tectora_core::model::PitchBreak;

/// Xorshift: the same roofs on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.next() % of.len() as u64) as usize]
    }

    /// A length on the half-metre grid in `lo..=hi` metres.
    fn len(&mut self, lo: u64, hi: u64) -> f64 {
        (2 * lo + self.next() % (2 * (hi - lo) + 1)) as f64 / 2.0
    }
}

/// The roofs in their order, each with its class. The order and the numbers
/// drawn are part of `tests/fixtures/port_frozen/plain_roofs.json`: a change
/// here makes its figures belong to other roofs.
pub fn plain_roofs() -> Vec<(&'static str, Project)> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    (0..600).map(|i| plain_roof(i, &mut rng)).collect()
}

fn plain_roof(i: usize, rng: &mut Rng) -> (&'static str, Project) {
    let pitch = rng.pick(&[20.0, 25.0, 30.0, 35.0, 40.0, 45.0]);
    let ov = rng.pick(&[0.0, 0.3, 0.5]);
    let e = 3.0;
    match i % 4 {
        0 => {
            let (w, d) = (rng.len(6, 14), rng.len(4, 9));
            let mut defs = [(pitch, e, ov); 4];
            for k in [1, 3] {
                if rng.next().is_multiple_of(2) {
                    defs[k] = (G, e, ov);
                }
            }
            defs[2].0 = rng.pick(&[pitch, pitch, 25.0, 50.0]);
            ("rectangle", rect(w, d, defs))
        }
        1 => {
            let (w, d, a, b) = (rng.len(8, 14), rng.len(8, 14), rng.len(3, 6), rng.len(3, 6));
            (
                "L",
                uniform(
                    &[(0.0, 0.0), (w, 0.0), (w, a), (b, a), (b, d), (0.0, d)],
                    pitch,
                    e,
                    ov,
                ),
            )
        }
        2 => {
            let (w, a, s, t, d) = (
                rng.len(10, 14),
                rng.len(3, 5),
                rng.len(1, 3),
                rng.len(3, 5),
                rng.len(3, 6),
            );
            (
                "T",
                uniform(
                    &[
                        (0.0, 0.0),
                        (w, 0.0),
                        (w, a),
                        (s + t, a),
                        (s + t, a + d),
                        (s, a + d),
                        (s, a),
                        (0.0, a),
                    ],
                    pitch,
                    e,
                    ov,
                ),
            )
        }
        _ => {
            let (w, d) = (rng.len(6, 14), rng.len(4, 9));
            let mut p = rect(
                w,
                d,
                [(pitch, e, ov), (G, e, ov), (pitch, e, ov), (G, e, ov)],
            );
            for k in [0, 2] {
                p.parts[0].edges[k].breaks = vec![PitchBreak {
                    height: e + 1.0,
                    pitch_deg: pitch - 10.0,
                }];
            }
            ("gambrel", p)
        }
    }
}
