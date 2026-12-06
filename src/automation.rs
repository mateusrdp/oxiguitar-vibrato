// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Automation (mateusrdp/oxiguitar-ai#26): what the vibrato's windows do,
//! run with options by other plugins and the command line, without a
//! window. Nothing runs unless asked.
//!
//! - The palette's Vibrato and Wide Vibrato, with options: the mark on the
//!   notes `where` and `strings` name (the core's way of naming places;
//!   without either, the notes the selection names, as the window takes
//!   them), with its depth, speed and randomness, as the window's OK
//!   writes it.
//! - `remove`, hidden: takes the vibrato off those notes.
//! - Vibrato…, with options: the plugin's randomness, as its window's OK
//!   keeps it.
//!
//! Each change to the score is one step Undo takes back.

use oxiguitar_plugin::automation::Where;
use oxiguitar_plugin::score::{NotePlace, Score, Vibrato as Kind};
use oxiguitar_plugin::serde_json::{Map, Value};
use oxiguitar_plugin::{Error, ErrorKind, Host};

use crate::editor::{self, Place, mark_of, note_at, write_marks};
use crate::settings::Settings;
use crate::shape::{DEPTH, RANDOMNESS, SPEED, Shape};

fn invalid(why: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, why)
}

/// The options as an object holding only `keys`.
fn object<'a>(options: &'a Value, keys: &[&str]) -> Result<&'a Map<String, Value>, Error> {
    let Value::Object(map) = options else {
        return Err(invalid(
            "the options are an object, such as {\"where\": {\"track\": 1, \"bars\": 3}, \"depth\": 80}",
        ));
    };
    match map.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => Err(invalid(format!(
            "unknown option {k:?}; the options are {}",
            keys.join(", ")
        ))),
        None => Ok(map),
    }
}

/// A number option within `range`, if given.
fn number(
    map: &Map<String, Value>,
    key: &str,
    range: (f64, f64),
    unit: &str,
) -> Result<Option<f64>, Error> {
    match map.get(key) {
        None => Ok(None),
        Some(v) => match v.as_f64() {
            Some(n) if (range.0..=range.1).contains(&n) => Ok(Some(n)),
            _ => Err(invalid(format!(
                "{key:?} is {} to {} {unit}",
                range.0, range.1
            ))),
        },
    }
}

/// The notes the options name, in the score as it is.
fn places(host: &Host, score: &Score, map: &Map<String, Value>) -> Result<Vec<Place>, Error> {
    let strings: Vec<u8> = match map.get("strings") {
        None => Vec::new(),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| v.as_u64().filter(|s| (1..=12).contains(s)).map(|s| s as u8))
            .collect::<Option<_>>()
            .ok_or_else(|| invalid("\"strings\" is a list of strings, from 1, the highest"))?,
        Some(_) => return Err(invalid("\"strings\" is a list such as [1, 2]")),
    };
    let selection = host.selection()?;
    let mut out: Vec<Place> = if map.contains_key("where") || !strings.is_empty() {
        let beats = Where::of(map)
            .map_err(invalid)?
            .beats(score, selection)
            .map_err(invalid)?;
        beats
            .into_iter()
            .flat_map(|b| editor::places(score, &every_note(b)))
            .collect()
    } else {
        selection
            .map(|s| editor::places(score, &s))
            .ok_or_else(|| invalid("no score is open"))?
    };
    out.retain(|p| {
        note_at(score, *p).is_some_and(|n| match n.place {
            NotePlace::Fretted { string, .. } => strings.is_empty() || strings.contains(&string),
            NotePlace::Pitched(_) => strings.is_empty(),
        })
    });
    if out.is_empty() {
        return Err(invalid("no note there"));
    }
    Ok(out)
}

/// A beat named as the caret on no string: what names its every note.
fn every_note(b: oxiguitar_plugin::automation::BeatPlace) -> oxiguitar_plugin::Selection {
    let i = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    oxiguitar_plugin::Selection::Caret {
        track: i(b.track),
        staff: i(b.staff),
        voice: i(b.voice),
        bar: i(b.bar),
        beat: i(b.beat),
        string: 0,
    }
}

/// Vibrato or Wide Vibrato run as told: the mark, with its depth, speed
/// and randomness (the kind's own, and the plugin's randomness, when not
/// given), on every note named.
pub fn mark(host: &Host, kind: Kind, options: &Value) -> Result<String, Error> {
    let map = object(
        options,
        &["where", "strings", "depth", "speed", "randomness"],
    )?;
    let mut shape = Shape::of(kind);
    if let Some(d) = number(map, "depth", DEPTH, "cents")? {
        shape.depth = d;
    }
    if let Some(s) = number(map, "speed", SPEED, "a second")? {
        shape.speed = s;
    }
    shape.randomness = number(map, "randomness", RANDOMNESS, "%")?;
    let Some((_, score)) = host.score()? else {
        return Err(invalid("no score is open"));
    };
    let places = places(host, &score, map)?;
    let own = (shape != Shape::of(kind)).then_some(shape);
    write_marks(host, &places, Some(&(kind, own)))?;
    let name = match kind {
        Kind::Slight => "slight",
        Kind::Wide => "wide",
    };
    Ok(format!("Vibrato: {name} on {} note(s).", places.len()))
}

/// The tool `remove`: the vibrato off every note named that has one.
#[derive(Debug)]
pub struct Remove {
    /// The host.
    pub host: Host,
}

impl oxiguitar_plugin::Tool for Remove {
    fn run(&self, options: Option<&Value>) -> Result<String, Error> {
        let empty = Value::Object(Map::new());
        let map = object(options.unwrap_or(&empty), &["where", "strings"])?;
        let Some((_, score)) = self.host.score()? else {
            return Err(invalid("no score is open"));
        };
        let marked: Vec<Place> = places(&self.host, &score, map)?
            .into_iter()
            .filter(|p| note_at(&score, *p).and_then(mark_of).is_some())
            .collect();
        if marked.is_empty() {
            return Ok("Vibrato: no vibrato there to take off.".into());
        }
        write_marks(&self.host, &marked, None)?;
        Ok(format!("Vibrato: taken off {} note(s).", marked.len()))
    }
}

/// Vibrato… run as told: the randomness every vibrato without its own
/// plays.
pub fn settings(host: &Host, settings: &Settings, options: &Value) -> Result<String, Error> {
    let map = object(options, &["randomness"])?;
    let r = number(map, "randomness", RANDOMNESS, "%")?
        .ok_or_else(|| invalid("Vibrato… needs \"randomness\", in percent"))?;
    settings.keep(host, r)?;
    Ok(format!("Vibrato: randomness {:.0} %.", settings.kept()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiguitar_plugin::api::message::{HostAnswer, HostRequest};
    use oxiguitar_plugin::score::{Bar, Beat, BeatKind, MasterBar, Note, Staff, Track, Voice};
    use oxiguitar_plugin::serde_json::json;
    use oxiguitar_plugin::{HostServices, Selection, Tool};
    use std::sync::{Arc, Mutex};

    /// A core with one track, "Lead", of two bars, each a chord on strings
    /// 1 and 2 and a rest, keeping what is applied and the settings.
    #[derive(Default)]
    struct Core {
        score: Mutex<Option<Score>>,
        settings: Mutex<String>,
    }

    fn song() -> Score {
        let note = |string| Note {
            place: NotePlace::Fretted { string, fret: 7 },
            tie: false,
            dynamic: oxiguitar_plugin::score::Dynamic::MF,
            effects: Default::default(),
            spelling: None,
            plugins: Default::default(),
        };
        let bar = || Bar {
            voices: vec![Voice {
                beats: vec![
                    Beat {
                        kind: BeatKind::Notes,
                        notes: vec![note(1), note(2)],
                        ..Beat::default()
                    },
                    Beat {
                        kind: BeatKind::Rest,
                        ..Beat::default()
                    },
                ],
            }],
            ..Bar::default()
        };
        Score {
            master_bars: vec![MasterBar::default(); 2],
            tracks: vec![Track {
                name: "Lead".into(),
                staves: vec![Staff {
                    bars: vec![bar(), bar()],
                    ..Staff::default()
                }],
                ..Track::default()
            }],
            ..Score::default()
        }
    }

    impl HostServices for Core {
        fn request(&self, request: HostRequest<'_>) -> Result<HostAnswer<'static>, Error> {
            Ok(match request {
                HostRequest::Score => HostAnswer::Score {
                    revision: 1,
                    score: self.score.lock().unwrap().clone().map(Box::new),
                },
                HostRequest::Apply { score, .. } => {
                    *self.score.lock().unwrap() = Some(*score);
                    HostAnswer::Done
                }
                HostRequest::Selection => HostAnswer::Selection(Some(Selection::Caret {
                    track: 0,
                    staff: 0,
                    voice: 0,
                    bar: 1,
                    beat: 0,
                    string: 2,
                })),
                HostRequest::Settings => {
                    HostAnswer::Settings(self.settings.lock().unwrap().clone())
                }
                HostRequest::SetSettings { json } => {
                    *self.settings.lock().unwrap() = json;
                    HostAnswer::Done
                }
                _ => return Err(Error::not_found("not here")),
            })
        }
    }

    fn host() -> (Host, Arc<Core>) {
        let core = Arc::new(Core {
            score: Mutex::new(Some(song())),
            settings: Mutex::new("{}".into()),
        });
        (Host::new(core.clone()), core)
    }

    /// Each note's mark, bar by bar, string 1 then 2.
    fn marks(core: &Core) -> Vec<Option<(Kind, Option<Shape>)>> {
        let score = core.score.lock().unwrap().clone().unwrap();
        score.tracks[0].staves[0]
            .bars
            .iter()
            .flat_map(|b| b.voices[0].beats[0].notes.iter().map(mark_of))
            .collect()
    }

    #[test]
    fn vibrato_goes_where_asked_with_its_shape_and_comes_off() {
        let (host, core) = host();
        let report = mark(
            &host,
            Kind::Wide,
            &json!({"where": {"track": "lead"}, "strings": [1], "depth": 150, "speed": 4, "randomness": 0}),
        )
        .unwrap();
        assert_eq!(report, "Vibrato: wide on 2 note(s).");
        let m = marks(&core);
        let shape = Shape {
            depth: 150.0,
            speed: 4.0,
            randomness: Some(0.0),
        };
        assert_eq!(m[0], Some((Kind::Wide, Some(shape))));
        assert_eq!(m[1], None);
        // The caret's note, its kind's own, when no place is named.
        mark(&host, Kind::Slight, &json!({})).unwrap();
        assert_eq!(marks(&core)[3], Some((Kind::Slight, None)));
        let report = Remove { host: host.clone() }
            .run(Some(&json!({"where": {"bars": 1}})))
            .unwrap();
        assert_eq!(report, "Vibrato: taken off 1 note(s).");
        assert!(marks(&core)[0].is_none() && marks(&core)[2].is_some());
        for (o, says) in [
            (json!({"depth": 1}), "\"depth\" is 5 to 200"),
            (json!({"speed": "fast"}), "\"speed\" is 1 to 10"),
            (json!({"strings": [0]}), "a list of strings"),
            (json!({"where": {"track": "Bass"}}), "no track is named"),
            (json!({"where": {"bars": 1, "beats": 2}}), "no note there"),
            (json!({"wide": true}), "unknown option"),
        ] {
            let why = mark(&host, Kind::Slight, &o).unwrap_err().to_string();
            assert!(why.contains(says), "{o}: {why}");
        }
    }

    #[test]
    fn the_randomness_is_set_as_its_window_keeps_it() {
        let (host, core) = host();
        let s = Settings::new(&host);
        assert_eq!(s.kept(), crate::settings::DEFAULT);
        let report = settings(&host, &s, &json!({"randomness": 25})).unwrap();
        assert_eq!(report, "Vibrato: randomness 25 %.");
        assert!(core.settings.lock().unwrap().contains("25"));
        assert!(settings(&host, &s, &json!({})).is_err());
        assert!(settings(&host, &s, &json!({"randomness": 90})).is_err());
    }
}
