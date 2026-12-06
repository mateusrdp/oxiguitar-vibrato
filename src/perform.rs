// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! How the plugin plays vibrato (`performs` in the manifest): every note
//! with a vibrato gets it as its pitch curve ([`crate::wave`]), on top of
//! whatever bend it already has, and loses the vibrato bits of its flags,
//! so the instrument doesn't add a vibrato of its own.
//!
//! Which vibrato a note plays:
//!
//! - A left-hand vibrato mark with this plugin's data on the note: that.
//!   Data without the mark is left over (the mark was taken off elsewhere,
//!   such as the Note tab) and plays nothing.
//! - A left-hand mark alone, as Guitar Pro and the other formats write it:
//!   its kind's own ([`Shape::of`]).
//! - The whammy bar's vibrato on the beat: around the note, as deep and as
//!   fast as the MIDI plugin played it (30 or 60 cents each way, 5.5 or 4.5
//!   times a second).
//! - A vibrato the timeline carried onto a tied note's first beat: its
//!   kind's own.
//!
//! Randomness is the note's own, or the plugin's setting. The manifest's
//! `performs_every_beat` gives every beat of the track with its notes,
//! which is where a note's mark and data are.

use std::collections::HashMap;

use oxiguitar_plugin::api::realtime::flags;
use oxiguitar_plugin::score::{Beat, Note, NotePlace, Vibrato as Kind};
use oxiguitar_plugin::{Perform, PlayedNote};

use crate::shape::Shape;
use crate::wave::{Wave, add};

/// The flag bits the instrument would play a vibrato of its own for.
const BITS: u16 = flags::VIBRATO | flags::WIDE_VIBRATO;

/// The note a played note was played from: on its string, or at its key on
/// an instrument without strings.
pub fn note_of<'a>(beat: &'a Beat, played: &PlayedNote) -> Option<&'a Note> {
    beat.notes.iter().find(|n| match n.place {
        NotePlace::Fretted { string, .. } => string == played.string,
        NotePlace::Pitched(p) => played.string == 0 && p.0 == played.key,
    })
}

/// The whammy bar's vibrato: (depth from the bottom of the swing to its
/// top, speed).
fn bar_shape(kind: Kind) -> (f64, f64) {
    match kind {
        Kind::Slight => (60.0, 5.5),
        Kind::Wide => (120.0, 4.5),
    }
}

/// A note's seed for the randomness: its place in the playing, so every
/// note, and every time a repeat plays it, wanders its own way.
fn seed(track: u32, n: &PlayedNote) -> u64 {
    (u64::from(n.visit) << 32)
        ^ (u64::from(n.beat) << 16)
        ^ (u64::from(n.voice) << 12)
        ^ (u64::from(n.staff) << 8)
        ^ u64::from(n.string)
        ^ (u64::from(track) << 56)
        ^ (u64::from(n.key) << 24)
}

/// The vibrato a note plays, if any.
fn wave_of(n: &PlayedNote, beat: Option<&Beat>, randomness: f64) -> Option<Wave> {
    let note = beat.and_then(|b| note_of(b, n));
    let hand = |shape: Shape| Wave {
        depth: shape.depth,
        speed: shape.speed,
        randomness: shape.randomness.unwrap_or(randomness) / 100.0,
        centred: false,
    };
    if let Some((note, kind)) = note.and_then(|note| Some((note, note.effects.vibrato?))) {
        let kept = note
            .plugins
            .get(crate::ID)
            .and_then(|d| Shape::from_text(d));
        return Some(hand(kept.unwrap_or_else(|| Shape::of(kind))));
    }
    if n.flags & BITS == 0 {
        return None;
    }
    if let Some(kind) = beat.and_then(|b| b.effects.bridge_vibrato) {
        let (depth, speed) = bar_shape(kind);
        return Some(Wave {
            depth,
            speed,
            randomness: randomness / 100.0,
            centred: true,
        });
    }
    let kind = if n.flags & flags::WIDE_VIBRATO != 0 {
        Kind::Wide
    } else {
        Kind::Slight
    };
    Some(hand(Shape::of(kind)))
}

/// The track's notes with their vibrato as pitch curves; `randomness` is
/// the plugin's setting, in percent.
pub fn perform(track: &Perform, randomness: f64) -> Vec<PlayedNote> {
    let beats: HashMap<(u32, u32, u32, u32), &Beat> = track
        .beats
        .iter()
        .map(|b| ((b.staff, b.bar, b.voice, b.beat), &*b.content))
        .collect();
    let bar = |visit: u32| track.visits.get(visit as usize).copied();
    let mut notes = track.notes.clone();
    for n in &mut notes {
        let beat = bar(n.visit).and_then(|bar| beats.get(&(n.staff, bar, n.voice, n.beat)));
        let Some(wave) = wave_of(n, beat.copied(), randomness) else {
            continue;
        };
        let points = wave.points(n.start, n.end, seed(track.track, n));
        n.pitch = add(&n.pitch, &points);
        n.flags &= !BITS;
    }
    notes
}

#[cfg(test)]
mod tests {
    use oxiguitar_plugin::api::message::PerformStaff;
    use oxiguitar_plugin::api::realtime::attack;
    use oxiguitar_plugin::score::BeatKind;
    use oxiguitar_plugin::{InstrumentClass, PlayedBeat};

    use super::*;

    /// A note on `string` of beat `beat`, a second long from `beat`
    /// seconds, with these flags.
    fn played(beat: u32, string: u8, flags: u16) -> PlayedNote {
        PlayedNote {
            staff: 0,
            voice: 0,
            visit: 0,
            beat,
            string,
            key: 64,
            start: f64::from(beat),
            end: f64::from(beat) + 1.0,
            velocity: 95,
            sound: 0,
            harmonic: 0,
            attack: attack::PICKED,
            flags,
            pitch: Vec::new(),
        }
    }

    /// A beat with a note on string 1, its vibrato mark and data.
    fn beat(at: u32, mark: Option<Kind>, data: Option<&str>, bar: Option<Kind>) -> PlayedBeat {
        let mut note = Note {
            place: NotePlace::Fretted { string: 1, fret: 0 },
            tie: false,
            dynamic: oxiguitar_plugin::score::Dynamic::MF,
            effects: Default::default(),
            spelling: None,
            plugins: Default::default(),
        };
        note.effects.vibrato = mark;
        if let Some(d) = data {
            note.plugins.insert(crate::ID.into(), d.into());
        }
        let mut content = Beat {
            kind: BeatKind::Notes,
            notes: vec![note],
            ..Beat::default()
        };
        content.effects.bridge_vibrato = bar;
        PlayedBeat {
            start: f64::from(at),
            end: f64::from(at) + 1.0,
            staff: 0,
            bar: 0,
            voice: 0,
            beat: at,
            content: Box::new(content),
        }
    }

    fn track(notes: Vec<PlayedNote>, beats: Vec<PlayedBeat>) -> Perform {
        Perform {
            track: 0,
            class: InstrumentClass::Fretted,
            visits: vec![0],
            notes,
            beats,
            program: 29,
            staves: vec![PerformStaff {
                tuning: vec![64, 59, 55, 50, 45, 40],
                capo: 0,
            }],
            settings: "{}".into(),
        }
    }

    fn range(n: &PlayedNote) -> (i32, i32) {
        n.pitch
            .iter()
            .fold((i32::MAX, i32::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)))
    }

    #[test]
    fn a_mark_plays_its_data_its_kind_or_the_bar_s_and_loses_its_flags() {
        let ours = r#"{"depth": 150, "speed": 3, "randomness": 0}"#;
        let notes = vec![
            played(0, 1, flags::VIBRATO),
            played(1, 1, flags::WIDE_VIBRATO),
            played(2, 1, flags::VIBRATO),
            played(3, 1, flags::WIDE_VIBRATO),
            played(4, 1, 0),
        ];
        let beats = vec![
            beat(0, Some(Kind::Slight), Some(ours), None),
            beat(1, Some(Kind::Wide), None, None),
            beat(2, None, None, Some(Kind::Slight)),
            // Carried from a tied note: no mark on its first beat.
            beat(3, None, None, None),
            // Data left over without the mark: nothing.
            beat(4, None, Some(ours), None),
        ];
        let out = perform(&track(notes, beats), 0.0);
        assert!(out.iter().all(|n| n.flags & BITS == 0));
        assert_eq!(range(&out[0]), (0, 150));
        assert_eq!(range(&out[1]), (0, 100));
        assert_eq!(range(&out[2]), (-30, 30));
        assert_eq!(range(&out[3]), (0, 100));
        assert!(out[4].pitch.is_empty());
        // Three pushes a second: the curve's tops 1/3 s apart.
        let tops = out[0].pitch.iter().filter(|p| p.1 == 150).count();
        assert_eq!(tops, 3);
    }

    #[test]
    fn randomness_is_the_note_s_or_the_setting_and_a_bend_stays_under_it() {
        let own = r#"{"depth": 100, "speed": 5, "randomness": 0}"#;
        let mut bent = played(0, 1, flags::VIBRATO);
        bent.pitch = vec![(0.0, 0), (0.5, 200)];
        let notes = vec![bent, played(1, 1, flags::VIBRATO)];
        let beats = vec![
            beat(0, Some(Kind::Wide), Some(own), None),
            beat(1, Some(Kind::Wide), None, None),
        ];
        let input = track(notes, beats);
        let out = perform(&input, 10.0);
        // The bend's 200 cents with the vibrato's 100 on top, no wandering.
        assert_eq!(range(&out[0]), (0, 300));
        // The setting's 10 %: up to 110 cents.
        let (_, high) = range(&out[1]);
        assert!(high > 100 && high <= 110, "{high}");
        // Played twice, it sounds the same.
        assert_eq!(perform(&input, 10.0), out);
    }
}
