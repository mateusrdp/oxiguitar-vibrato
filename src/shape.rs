// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! What a note's vibrato is. The score has the mark itself (slight or wide,
//! as Guitar Pro writes it); how the hand plays it is this plugin's own,
//! kept on the note (OxiGuitar carries it with the note and saves it in the
//! song's `.oxg` file), as
//!
//! ```json
//! {"depth": 100, "speed": 5, "randomness": 10}
//! ```
//!
//! `depth` how far the string is pushed above the note, in cents; `speed`
//! how many times a second; `randomness` how much each push and its timing
//! wander, in percent, which only a note that has its own keeps (without it
//! the note follows the plugin's setting, [`crate::settings`]). A mark with
//! no data plays its kind's own ([`Shape::of`]).

use oxiguitar_plugin::score::Vibrato as Kind;
use oxiguitar_plugin::serde_json::{self, Map, Value, json};

/// The least and the most depth, in cents.
pub const DEPTH: (f64, f64) = (5.0, 200.0);

/// The slowest and the fastest speed, in pushes a second.
pub const SPEED: (f64, f64) = (1.0, 10.0);

/// The least and the most randomness, in percent.
pub const RANDOMNESS: (f64, f64) = (0.0, 50.0);

/// How a note's vibrato is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// How far above the note the string is pushed, in cents.
    pub depth: f64,
    /// Pushes a second.
    pub speed: f64,
    /// The note's own randomness, in percent; `None` follows the plugin's
    /// setting.
    pub randomness: Option<f64>,
}

impl Shape {
    /// A kind's own vibrato. A slight one pushes 40 cents five and a half
    /// times a second; a wide one a semitone every 200 ms, the issue's
    /// example (mateusrdp/oxiguitar#379).
    pub fn of(kind: Kind) -> Shape {
        let (depth, speed) = match kind {
            Kind::Slight => (40.0, 5.5),
            Kind::Wide => (100.0, 5.0),
        };
        Shape {
            depth,
            speed,
            randomness: None,
        }
    }

    /// The shape kept on a note; `None` for what isn't one. Values out of
    /// range are brought into it.
    pub fn from_text(text: &str) -> Option<Shape> {
        let value: Map<String, Value> = serde_json::from_str(text).ok()?;
        let number = |key: &str, (low, high): (f64, f64)| {
            value
                .get(key)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .map(|n| n.clamp(low, high))
        };
        Some(Shape {
            depth: number("depth", DEPTH)?,
            speed: number("speed", SPEED)?,
            randomness: number("randomness", RANDOMNESS),
        })
    }

    /// The shape as kept on a note.
    pub fn to_text(&self) -> String {
        let mut map = Map::new();
        map.insert("depth".into(), json!(round(self.depth, 1.0)));
        map.insert("speed".into(), json!(round(self.speed, 10.0)));
        if let Some(r) = self.randomness {
            map.insert("randomness".into(), json!(round(r, 1.0)));
        }
        Value::Object(map).to_string()
    }
}

/// `n` to the nearest `1 / per`, so a value reads as it was set (5.5, not
/// 5.499999).
pub fn round(n: f64, per: f64) -> f64 {
    (n * per).round() / per
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_s_own_vibrato_is_slight_or_a_semitone_every_200_ms() {
        assert_eq!(
            Shape::of(Kind::Slight),
            Shape {
                depth: 40.0,
                speed: 5.5,
                randomness: None
            }
        );
        let wide = Shape::of(Kind::Wide);
        assert_eq!((wide.depth, 1000.0 / wide.speed), (100.0, 200.0));
    }

    #[test]
    fn a_kept_shape_is_read_back_in_range() {
        let shape = Shape {
            depth: 75.0,
            speed: 6.5,
            randomness: Some(20.0),
        };
        assert_eq!(Shape::from_text(&shape.to_text()), Some(shape));
        let own = Shape {
            randomness: None,
            ..shape
        };
        assert_eq!(own.to_text(), r#"{"depth":75.0,"speed":6.5}"#);
        assert_eq!(
            Shape::from_text(r#"{"depth": 900, "speed": 0, "randomness": -4, "later": 1}"#),
            Some(Shape {
                depth: 200.0,
                speed: 1.0,
                randomness: Some(0.0)
            })
        );
        for none in [
            "",
            "{}",
            "[1]",
            r#"{"depth": 50}"#,
            r#"{"depth": "x", "speed": 5}"#,
        ] {
            assert_eq!(Shape::from_text(none), None, "{none}");
        }
    }
}
