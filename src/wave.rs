// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! A note's vibrato as its pitch curve, the way instruments take it:
//! points of (seconds of the score, cents above the note's key), straight
//! lines between them (`PlayedNote::pitch`).
//!
//! The fretting hand pushes the string and lets it back, so its vibrato
//! only ever rises above the note: each push goes from the note up to the
//! depth and back. The whammy bar's goes both ways around the note. Both
//! reach their full depth over the note's first 0.1 s, as the MIDI plugin's
//! own vibrato did.
//!
//! With randomness `r`, each push is up to `r` deeper and up to `r / 2`
//! longer or shorter, as in the issue's example (mateusrdp/oxiguitar#379:
//! a semitone plus up to 10 cents, every 200 ms give or take 5 %, for 10 %).
//! The wandering comes from a generator seeded by the note's place, so a
//! note sounds the same each time it is played.

use std::f64::consts::TAU;

/// The seconds a vibrato takes to reach its full depth.
pub const RISE: f64 = 0.1;

/// Points per push: enough that straight lines between them follow the
/// curve within a fraction of a cent of its depth.
const POINTS: usize = 16;

/// A vibrato, ready to be drawn over a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// The push's height, in cents (from the bottom of the swing to its
    /// top).
    pub depth: f64,
    /// Pushes a second.
    pub speed: f64,
    /// How much each push wanders, from 0 to 1.
    pub randomness: f64,
    /// Around the note (the whammy bar's), not only above it.
    pub centred: bool,
}

impl Wave {
    /// Where the swing is at `x` of a push (0 to 1), from 0 to 1 of the
    /// depth; around 0 when centred.
    fn at(&self, x: f64) -> f64 {
        if self.centred {
            (TAU * x).sin() / 2.0
        } else {
            (1.0 - (TAU * x).cos()) / 2.0
        }
    }

    /// The vibrato from `start` to `end` seconds, as (seconds, cents)
    /// points in time order; `seed` picks the wandering.
    pub fn points(&self, start: f64, end: f64, seed: u64) -> Vec<(f64, f64)> {
        // Times and sizes that aren't numbers make no vibrato either.
        let real = end.is_finite() && start.is_finite() && end > start;
        if !real || self.speed <= 0.0 || self.depth <= 0.0 {
            return Vec::new();
        }
        let mut rng = fastrand::Rng::with_seed(seed);
        let r = self.randomness.clamp(0.0, 1.0);
        let rise = |t: f64| ((t - start) / RISE).clamp(0.0, 1.0);
        let mut out = Vec::new();
        let mut at = start;
        while at < end {
            let period = (1.0 + r / 2.0 * (rng.f64() * 2.0 - 1.0)) / self.speed;
            let depth = self.depth * (1.0 + r * rng.f64());
            for i in 0..POINTS {
                let x = i as f64 / POINTS as f64;
                let t = at + period * x;
                if t >= end {
                    let x = (end - at) / period;
                    out.push((end, depth * rise(end) * self.at(x)));
                    return out;
                }
                out.push((t, depth * rise(t) * self.at(x)));
            }
            at += period;
        }
        out.push((end, 0.0));
        out
    }
}

/// A curve's value at `t`: straight lines between its points, held before
/// the first and after the last; 0 without points.
fn value_at(curve: &[(f64, f64)], t: f64) -> f64 {
    let next = curve.partition_point(|p| p.0 <= t);
    match (
        next.checked_sub(1).and_then(|i| curve.get(i)),
        curve.get(next),
    ) {
        (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
        (Some(a), _) => a.1,
        (None, Some(b)) => b.1,
        (None, None) => 0.0,
    }
}

/// `base` (a note's pitch curve, as the timeline gave it: bends, the
/// whammy bar, slides) with `wave` (from [`Wave::points`]) on top: a point
/// wherever either has one.
pub fn add(base: &[(f64, i32)], wave: &[(f64, f64)]) -> Vec<(f64, i32)> {
    let (Some(first), Some(last)) = (wave.first(), wave.last()) else {
        return base.to_vec();
    };
    let base: Vec<(f64, f64)> = base.iter().map(|&(t, c)| (t, f64::from(c))).collect();
    let mut times: Vec<f64> = base
        .iter()
        .chain(wave)
        .map(|p| p.0)
        .filter(|t| t.is_finite())
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    times
        .into_iter()
        .map(|t| {
            let on = (first.0..=last.0).contains(&t);
            let vibrato = if on { value_at(wave, t) } else { 0.0 };
            (t, (value_at(&base, t) + vibrato).round() as i32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAND: Wave = Wave {
        depth: 100.0,
        speed: 5.0,
        randomness: 0.0,
        centred: false,
    };

    #[test]
    fn the_hand_pushes_above_the_note_and_the_bar_goes_both_ways() {
        let points = HAND.points(1.0, 2.0, 7);
        let (low, high) = points
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)));
        assert_eq!(low, 0.0);
        assert!((high - 100.0).abs() < 1e-9, "{high}");
        // Five pushes in the second: the top of each 200 ms apart.
        let tops: Vec<f64> = points
            .windows(3)
            .filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1 && w[1].1 > 99.0)
            .map(|w| w[1].0)
            .collect();
        assert_eq!(tops.len(), 5);
        assert!(tops.windows(2).all(|w| ((w[1] - w[0]) - 0.2).abs() < 1e-9));
        // It reaches its depth over the first 0.1 s.
        assert!(
            points
                .iter()
                .filter(|p| p.0 < 1.0 + RISE / 2.0)
                .all(|p| p.1 < 51.0)
        );
        assert_eq!(points.first().map(|p| p.0), Some(1.0));
        assert_eq!(points.last().map(|p| p.0), Some(2.0));
        let bar = Wave {
            centred: true,
            ..HAND
        };
        let points = bar.points(0.0, 1.0, 7);
        assert!(points.iter().any(|p| p.1 < -49.0) && points.iter().any(|p| p.1 > 49.0));
    }

    #[test]
    fn randomness_wanders_within_its_bounds_and_the_same_seed_repeats() {
        let wandering = Wave {
            randomness: 0.1,
            ..HAND
        };
        let a = wandering.points(0.0, 4.0, 42);
        assert_eq!(a, wandering.points(0.0, 4.0, 42));
        assert_ne!(a, wandering.points(0.0, 4.0, 43));
        // A semitone plus up to 10 cents; every push 190 to 210 ms.
        let high = a.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        assert!(high > 100.0 && high <= 110.0, "{high}");
        let starts: Vec<f64> = a
            .iter()
            .enumerate()
            .filter(|(i, _)| i % POINTS == 0)
            .map(|(_, p)| p.0)
            .collect();
        for w in starts.windows(2) {
            let period = w[1] - w[0];
            assert!((0.19 - 1e-9..=0.21 + 1e-9).contains(&period), "{period}");
        }
        assert!(
            starts
                .windows(3)
                .any(|w| ((w[2] - w[1]) - (w[1] - w[0])).abs() > 1e-4)
        );
    }

    #[test]
    fn the_vibrato_goes_on_top_of_a_bend_and_nothing_makes_nothing() {
        let bend = [(0.0, 0), (1.0, 200)];
        let wave = [(0.5, 0.0), (0.6, 50.0), (0.7, 0.0)];
        assert_eq!(
            add(&bend, &wave),
            [(0.0, 0), (0.5, 100), (0.6, 170), (0.7, 140), (1.0, 200)]
        );
        assert_eq!(add(&bend, &[]), bend);
        assert_eq!(add(&[], &wave), [(0.5, 0), (0.6, 50), (0.7, 0)]);
        assert!(HAND.points(1.0, 1.0, 0).is_empty());
        assert!(Wave { depth: 0.0, ..HAND }.points(0.0, 1.0, 0).is_empty());
    }
}
