// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The palette's Vibrato and Wide Vibrato tools and the window they open
//! (`VibratoWindow` in `ui/vibrato.slint`): the mark's kind, its depth and
//! speed, its own randomness or the plugin's, and a drawing of one second
//! of it.
//!
//! A tool takes the notes the selection names (the note on the caret's
//! string, or every note of the selected beats), opens the window on the
//! first one's vibrato, or on the kind it was asked for when that note has
//! none, and leaves the rest to the window. OK writes the mark and its
//! shape on every one of those notes, as one change the user can undo.
//! The mark is the score's own (slight or wide), which every format keeps
//! and the page draws; the shape is this plugin's data on the note.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use oxiguitar_plugin::score::{BeatKind, Note, NotePlace, Score, Vibrato as Kind};
use oxiguitar_plugin::{Error, ErrorKind, Host, Selection, Tool, Value};

use crate::shape::{DEPTH, RANDOMNESS, SPEED, Shape, round};
use crate::wave::Wave;

/// The window's id in the manifest.
pub const DIALOG: &str = "editor";

/// The kinds offered, "Off" (no vibrato) first.
pub const KINDS: [&str; 3] = ["Off", "Slight", "Wide"];

/// The drawing: one second across, the depth up the side, in pixels.
const WIDTH: f64 = 404.0;
const HEIGHT: f64 = 180.0;
const LEFT: f64 = 44.0;
const TOP: f64 = 10.0;
const RIGHT: f64 = 396.0;
const BOTTOM: f64 = 170.0;

/// A note's place in the score: track, staff, bar, voice, beat, and the
/// note in the beat.
pub type Place = [usize; 6];

/// The window's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// An index into [`KINDS`].
    pub kind: usize,
    /// The vibrato as the window has it.
    pub shape: Shape,
    /// Something was changed, so OK applies it.
    pub changed: bool,
}

fn kind_of(index: usize) -> Option<Kind> {
    match index {
        1 => Some(Kind::Slight),
        2 => Some(Kind::Wide),
        _ => None,
    }
}

impl Form {
    /// The window opened on a note's vibrato (`here`); on a note without
    /// one it opens on the kind `asked` for, ready to be applied.
    pub fn open(here: Option<(Kind, Option<Shape>)>, asked: Kind) -> Form {
        let (kind, shape, changed) = match here {
            Some((kind, shape)) => (kind, shape.unwrap_or_else(|| Shape::of(kind)), false),
            None => (asked, Shape::of(asked), true),
        };
        Form {
            kind: match kind {
                Kind::Slight => 1,
                Kind::Wide => 2,
            },
            shape,
            changed,
        }
    }

    /// A callback of the window; `false` when nothing changed.
    pub fn on(&mut self, callback: &str, args: &[Value]) -> bool {
        let number = || match args.first() {
            Some(Value::Number(n)) if n.is_finite() => Some(*n),
            _ => None,
        };
        let before = self.clone();
        match (callback, number()) {
            ("kind-chosen", Some(i)) if i >= 0.0 && (i as usize) < KINDS.len() => {
                self.kind = i as usize;
                if let Some(kind) = kind_of(self.kind) {
                    self.shape = Shape {
                        randomness: self.shape.randomness,
                        ..Shape::of(kind)
                    };
                }
            }
            ("depth-slid", Some(d)) => self.shape.depth = round(d.clamp(DEPTH.0, DEPTH.1), 0.2),
            ("speed-slid", Some(s)) => self.shape.speed = round(s.clamp(SPEED.0, SPEED.1), 10.0),
            ("randomness-slid", Some(r)) => {
                self.shape.randomness = Some(r.round().clamp(RANDOMNESS.0, RANDOMNESS.1));
            }
            ("default", _) => self.shape.randomness = None,
            _ => return false,
        }
        let moved = *self != before;
        self.changed |= moved;
        moved
    }

    /// The mark the window makes: its kind, and its shape when that isn't
    /// the kind's own; `None` for no vibrato.
    pub fn mark(&self) -> Option<(Kind, Option<Shape>)> {
        let kind = kind_of(self.kind)?;
        Some((kind, (self.shape != Shape::of(kind)).then_some(self.shape)))
    }
}

/// What the tools and the window share.
#[derive(Debug, Default)]
pub struct Shared {
    state: Mutex<Option<(Vec<Place>, Form)>>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, Option<(Vec<Place>, Form)>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The note at `place`, if the score has it.
pub fn note_at(score: &Score, [t, s, bar, v, b, n]: Place) -> Option<&Note> {
    let beat = score
        .tracks
        .get(t)?
        .staves
        .get(s)?
        .bars
        .get(bar)?
        .voices
        .get(v)?
        .beats
        .get(b)?;
    (beat.kind == BeatKind::Notes).then_some(beat.notes.get(n)?)
}

fn note_at_mut(score: &mut Score, [t, s, bar, v, b, n]: Place) -> Option<&mut Note> {
    let beat = score
        .tracks
        .get_mut(t)?
        .staves
        .get_mut(s)?
        .bars
        .get_mut(bar)?
        .voices
        .get_mut(v)?
        .beats
        .get_mut(b)?;
    if beat.kind != BeatKind::Notes {
        return None;
    }
    beat.notes.get_mut(n)
}

/// Every note of the beat at `[t, s, bar, v, b]`, or only the one on
/// `string` when it isn't 0.
fn notes_of(score: &Score, [t, s, bar, v, b]: [usize; 5], string: u8, out: &mut Vec<Place>) {
    let Some(beat) = score
        .tracks
        .get(t)
        .and_then(|x| x.staves.get(s))
        .and_then(|x| x.bars.get(bar))
        .and_then(|x| x.voices.get(v))
        .and_then(|x| x.beats.get(b))
        .filter(|beat| beat.kind == BeatKind::Notes)
    else {
        return;
    };
    for (n, note) in beat.notes.iter().enumerate() {
        let on = match note.place {
            NotePlace::Fretted { string: at, .. } => string == 0 || at == string,
            NotePlace::Pitched(_) => string == 0,
        };
        if on {
            out.push([t, s, bar, v, b, n]);
        }
    }
}

/// The notes a selection names: the note on the caret's string (every
/// note of the caret's beat on a staff without strings), or every note of
/// the selected beats.
pub fn places(score: &Score, selection: &Selection) -> Vec<Place> {
    let i = |n: u32| n as usize;
    let mut out = Vec::new();
    match *selection {
        Selection::Caret {
            track,
            staff,
            voice,
            bar,
            beat,
            string,
        } => notes_of(
            score,
            [i(track), i(staff), i(bar), i(voice), i(beat)],
            string,
            &mut out,
        ),
        Selection::Beats {
            track,
            staff,
            voice,
            from,
            to,
        } => {
            let (t, s, v) = (i(track), i(staff), i(voice));
            for bar in i(from.bar)..=i(to.bar) {
                let count = score
                    .tracks
                    .get(t)
                    .and_then(|x| x.staves.get(s))
                    .and_then(|x| x.bars.get(bar))
                    .and_then(|x| x.voices.get(v))
                    .map_or(0, |x| x.beats.len());
                for b in 0..count {
                    let after = bar > i(from.bar) || b >= i(from.beat);
                    let before = bar < i(to.bar) || b <= i(to.beat);
                    if after && before {
                        notes_of(score, [t, s, bar, v, b], 0, &mut out);
                    }
                }
            }
        }
        Selection::Bars {
            first_track,
            last_track,
            first_bar,
            last_bar,
        } => {
            for t in i(first_track)..=i(last_track) {
                let Some(track) = score.tracks.get(t) else {
                    continue;
                };
                for (s, staff) in track.staves.iter().enumerate() {
                    for bar in i(first_bar)..=i(last_bar) {
                        let Some(b) = staff.bars.get(bar) else {
                            continue;
                        };
                        for (v, voice) in b.voices.iter().enumerate() {
                            for beat in 0..voice.beats.len() {
                                notes_of(score, [t, s, bar, v, beat], 0, &mut out);
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// A note's mark and the shape this plugin kept on it.
pub fn mark_of(note: &Note) -> Option<(Kind, Option<Shape>)> {
    let kind = note.effects.vibrato?;
    let shape = note
        .plugins
        .get(crate::ID)
        .and_then(|d| Shape::from_text(d));
    Some((kind, shape))
}

/// Gives a note a mark and its shape, or none; whatever else it has stays.
pub fn set_mark(note: &mut Note, mark: Option<&(Kind, Option<Shape>)>) {
    note.effects.vibrato = mark.map(|(kind, _)| *kind);
    match mark.and_then(|(_, shape)| shape.as_ref()) {
        Some(shape) => {
            note.plugins.insert(crate::ID.into(), shape.to_text());
        }
        None => {
            note.plugins.remove(crate::ID);
        }
    }
}

/// Writes `mark` (or none) on the notes at `places`, as one change named
/// Vibrato. An error when none of them is there any more.
pub fn write_marks(
    host: &Host,
    places: &[Place],
    mark: Option<&(Kind, Option<Shape>)>,
) -> Result<(), Error> {
    let Some((revision, mut score)) = host.score()? else {
        return Ok(());
    };
    let mut any = false;
    for place in places {
        if let Some(note) = note_at_mut(&mut score, *place) {
            set_mark(note, mark);
            any = true;
        }
    }
    if !any {
        return Err(Error::new(
            ErrorKind::Failed,
            "the notes the window was opened for are no longer there",
        ));
    }
    host.apply(revision, "Vibrato", score)
}

/// The drawing's scale: the cents at its top, so the deepest push (its
/// depth and the randomness) fits.
fn scale(cents: f64) -> f64 {
    [50.0, 100.0, 150.0, 200.0, 300.0]
        .into_iter()
        .find(|s| *s >= cents)
        .unwrap_or(300.0)
}

/// One second of the vibrato as SVG path commands on the drawing, the
/// grid's lines (a column every 100 ms, a row every quarter of the scale)
/// and the scale's top, in cents.
fn drawing(form: &Form, randomness: f64) -> (String, String, f64) {
    let r = form.shape.randomness.unwrap_or(randomness) / 100.0;
    let top = scale(form.shape.depth * (1.0 + r));
    let x = |t: f64| LEFT + (RIGHT - LEFT) * t;
    let y = |c: f64| BOTTOM - (BOTTOM - TOP) * c / top;
    let mut grid = String::new();
    for col in 0..=10 {
        let at = x(f64::from(col) / 10.0);
        let _ = write!(grid, "M {at} {TOP} L {at} {BOTTOM} ");
    }
    for row in 0..=4 {
        let at = y(top * f64::from(row) / 4.0);
        let _ = write!(grid, "M {LEFT} {at} L {RIGHT} {at} ");
    }
    let mut curve = String::new();
    if kind_of(form.kind).is_some() {
        let wave = Wave {
            depth: form.shape.depth,
            speed: form.shape.speed,
            randomness: r,
            centred: false,
        };
        for (i, (t, c)) in wave.points(0.0, 1.0, 1).iter().enumerate() {
            let _ = write!(
                curve,
                "{} {:.1} {:.1} ",
                if i == 0 { "M" } else { "L" },
                x(*t),
                y(*c)
            );
        }
    }
    (grid.trim_end().into(), curve.trim_end().into(), top)
}

/// What the window shows of `form` for `count` notes; `randomness` is the
/// plugin's setting.
pub fn properties(form: &Form, count: usize, randomness: f64) -> Vec<(String, Value)> {
    let on = kind_of(form.kind).is_some();
    let s = form.shape;
    let (grid, curve, top) = drawing(form, randomness);
    let number = Value::Number;
    let text = |t: String| Value::String(t);
    vec![
        (
            "kinds".into(),
            Value::List(KINDS.iter().map(|k| text((*k).into())).collect()),
        ),
        ("kind".into(), number(form.kind as f64)),
        ("can-shape".into(), Value::Bool(on)),
        ("depth".into(), number(s.depth)),
        ("depth-minimum".into(), number(DEPTH.0)),
        ("depth-maximum".into(), number(DEPTH.1)),
        ("depth-text".into(), text(format!("{:.0} cents", s.depth))),
        ("speed".into(), number(s.speed)),
        ("speed-minimum".into(), number(SPEED.0)),
        ("speed-maximum".into(), number(SPEED.1)),
        (
            "speed-text".into(),
            text(format!(
                "{:.1} a second, every {:.0} ms",
                s.speed,
                1000.0 / s.speed
            )),
        ),
        (
            "randomness".into(),
            number(s.randomness.unwrap_or(randomness)),
        ),
        ("randomness-minimum".into(), number(RANDOMNESS.0)),
        ("randomness-maximum".into(), number(RANDOMNESS.1)),
        (
            "randomness-text".into(),
            text(match s.randomness {
                Some(r) => format!("{r:.0} %"),
                None => format!("{randomness:.0} % (the plugin's)"),
            }),
        ),
        (
            "can-default".into(),
            Value::Bool(on && s.randomness.is_some()),
        ),
        ("drawing-width".into(), number(WIDTH)),
        ("drawing-height".into(), number(HEIGHT)),
        ("grid".into(), text(grid)),
        ("curve".into(), text(curve)),
        ("top-text".into(), text(format!("{top:.0}"))),
        ("top-y".into(), number(TOP)),
        ("bottom-y".into(), number(BOTTOM)),
        ("left-x".into(), number(LEFT)),
        (
            "notes".into(),
            text(if count > 1 {
                format!("{count} notes")
            } else {
                String::new()
            }),
        ),
    ]
}

/// A palette tool: Vibrato or Wide Vibrato.
#[derive(Debug)]
pub struct MarkTool {
    /// The kind it offers on a note that has none.
    pub kind: Kind,
    /// The host.
    pub host: Host,
    /// What it shares with the window.
    pub shared: Arc<Shared>,
    /// The plugin's setting, for the drawing.
    pub settings: Arc<crate::settings::Settings>,
}

impl Tool for MarkTool {
    /// From the palette, the window; run as told, the mark on the notes
    /// the options name (`crate::automation::mark`).
    fn run(&self, options: Option<&oxiguitar_plugin::serde_json::Value>) -> Result<String, Error> {
        if let Some(options) = options {
            return crate::automation::mark(&self.host, self.kind, options);
        }
        let Some((_, score)) = self.host.score()? else {
            return Ok("No score is open.".into());
        };
        let places = self
            .host
            .selection()?
            .map(|s| places(&score, &s))
            .unwrap_or_default();
        let Some(first) = places.first().and_then(|p| note_at(&score, *p)) else {
            return Ok("Put the caret on a note first: a vibrato goes on a note.".into());
        };
        let form = Form::open(mark_of(first), self.kind);
        let shown = properties(&form, places.len(), self.settings.kept());
        *self.shared.state() = Some((places, form));
        let opened = self
            .host
            .set_view(DIALOG, shown)
            .and_then(|()| self.host.show_view(DIALOG));
        if let Err(e) = opened {
            *self.shared.state() = None;
            return Err(e);
        }
        Ok(String::new())
    }
}

/// The window.
#[derive(Debug)]
pub struct Editor {
    /// The host.
    pub host: Host,
    /// What it shares with the tools.
    pub shared: Arc<Shared>,
    /// The plugin's setting, for the drawing.
    pub settings: Arc<crate::settings::Settings>,
}

impl Editor {
    /// A callback of the window but OK and Cancel: the window follows it.
    pub fn on(&self, callback: &str, args: &[Value]) -> Result<(), Error> {
        let shown = {
            let mut state = self.shared.state();
            let Some((places, form)) = state.as_mut() else {
                return Ok(());
            };
            if !form.on(callback, args) {
                return Ok(());
            }
            properties(form, places.len(), self.settings.kept())
        };
        self.host.set_view(DIALOG, shown)
    }

    /// OK (`ok`) writes the mark on the notes the window is for, as one
    /// change; Cancel, or the window closed, forgets it.
    pub fn finish(&self, ok: bool) -> Result<(), Error> {
        let Some((places, form)) = self.shared.state().take() else {
            return Ok(());
        };
        if !ok || !form.changed {
            return Ok(());
        }
        write_marks(&self.host, &places, form.mark().as_ref())
    }
}

#[cfg(test)]
mod tests {
    use oxiguitar_plugin::Position;
    use oxiguitar_plugin::score::{Bar, Beat, Pitch, Staff, Track, Voice};

    use super::*;

    fn note(place: NotePlace) -> Note {
        Note {
            place,
            tie: false,
            dynamic: oxiguitar_plugin::score::Dynamic::MF,
            effects: Default::default(),
            spelling: None,
            plugins: Default::default(),
        }
    }

    fn fretted(string: u8) -> Note {
        note(NotePlace::Fretted { string, fret: 5 })
    }

    /// One track, one bar: a two-note chord (strings 2 and 3), a rest, a
    /// note on string 1.
    fn score() -> Score {
        let notes = |n: Vec<Note>| Beat {
            kind: BeatKind::Notes,
            notes: n,
            ..Beat::default()
        };
        Score {
            tracks: vec![Track {
                staves: vec![Staff {
                    bars: vec![Bar {
                        voices: vec![Voice {
                            beats: vec![
                                notes(vec![fretted(2), fretted(3)]),
                                Beat {
                                    kind: BeatKind::Rest,
                                    ..Beat::default()
                                },
                                notes(vec![fretted(1)]),
                            ],
                        }],
                        ..Bar::default()
                    }],
                    ..Staff::default()
                }],
                ..Track::default()
            }],
            ..Score::default()
        }
    }

    #[test]
    fn a_selection_names_the_caret_s_note_or_every_selected_note() {
        let score = score();
        let caret = |beat, string| Selection::Caret {
            track: 0,
            staff: 0,
            voice: 0,
            bar: 0,
            beat,
            string,
        };
        assert_eq!(places(&score, &caret(0, 3)), [[0, 0, 0, 0, 0, 1]]);
        assert!(places(&score, &caret(0, 1)).is_empty());
        assert!(places(&score, &caret(1, 1)).is_empty());
        assert_eq!(places(&score, &caret(0, 0)).len(), 2);
        let run = Selection::Beats {
            track: 0,
            staff: 0,
            voice: 0,
            from: Position { bar: 0, beat: 0 },
            to: Position { bar: 0, beat: 2 },
        };
        assert_eq!(places(&score, &run).len(), 3);
        let bars = Selection::Bars {
            first_track: 0,
            last_track: 2,
            first_bar: 0,
            last_bar: 4,
        };
        assert_eq!(places(&score, &bars).len(), 3);
    }

    #[test]
    fn a_mark_and_its_shape_are_written_on_the_note_and_read_back() {
        let mut n = note(NotePlace::Pitched(Pitch(60)));
        n.plugins.insert("someone.else".into(), "{}".into());
        let shape = Shape {
            depth: 80.0,
            speed: 6.0,
            randomness: Some(20.0),
        };
        set_mark(&mut n, Some(&(Kind::Wide, Some(shape))));
        assert_eq!(mark_of(&n), Some((Kind::Wide, Some(shape))));
        set_mark(&mut n, Some(&(Kind::Slight, None)));
        assert_eq!(mark_of(&n), Some((Kind::Slight, None)));
        assert!(!n.plugins.contains_key(crate::ID));
        set_mark(&mut n, None);
        assert_eq!((mark_of(&n), n.plugins.len()), (None, 1));
    }

    fn get<'a>(p: &'a [(String, Value)], name: &str) -> &'a Value {
        &p.iter().find(|(n, _)| n == name).unwrap().1
    }

    #[test]
    fn the_window_opens_on_the_kind_asked_for_and_follows_its_controls() {
        let mut form = Form::open(None, Kind::Wide);
        assert!(form.changed);
        assert_eq!(form.mark(), Some((Kind::Wide, None)));
        let p = properties(&form, 3, 10.0);
        assert_eq!(get(&p, "notes"), &Value::String("3 notes".into()));
        assert_eq!(
            get(&p, "speed-text"),
            &Value::String("5.0 a second, every 200 ms".into())
        );
        assert_eq!(
            get(&p, "randomness-text"),
            &Value::String("10 % (the plugin's)".into())
        );
        // A semitone plus 10 %: the drawing's top is 150 cents.
        assert_eq!(get(&p, "top-text"), &Value::String("150".into()));
        assert_eq!(get(&p, "can-default"), &Value::Bool(false));
        assert!(form.on("depth-slid", &[Value::Number(63.0)]));
        assert!(form.on("speed-slid", &[Value::Number(6.04)]));
        assert!(form.on("randomness-slid", &[Value::Number(24.6)]));
        assert!(!form.on("speed-slid", &[Value::Number(6.0)]));
        assert_eq!(
            form.shape,
            Shape {
                depth: 65.0,
                speed: 6.0,
                randomness: Some(25.0)
            }
        );
        let p = properties(&form, 1, 10.0);
        assert_eq!(get(&p, "can-default"), &Value::Bool(true));
        assert_eq!(get(&p, "notes"), &Value::String(String::new()));
        // A kind picked: its own depth and speed, the randomness stays.
        assert!(form.on("kind-chosen", &[Value::Number(1.0)]));
        assert_eq!(form.mark().unwrap().1.unwrap().randomness, Some(25.0));
        assert!(form.on("default", &[]));
        assert_eq!(form.mark(), Some((Kind::Slight, None)));
        assert!(form.on("kind-chosen", &[Value::Number(0.0)]));
        assert_eq!(form.mark(), None);
        assert_eq!(
            get(&properties(&form, 1, 10.0), "curve"),
            &Value::String(String::new())
        );
        assert!(!form.on("kind-chosen", &[Value::Number(7.0)]));
    }

    #[test]
    fn a_note_s_own_vibrato_is_left_alone_until_changed() {
        let shape = Shape {
            depth: 120.0,
            speed: 4.0,
            randomness: None,
        };
        let form = Form::open(Some((Kind::Slight, Some(shape))), Kind::Wide);
        assert!(!form.changed);
        assert_eq!(KINDS[form.kind], "Slight");
        assert_eq!(form.mark(), Some((Kind::Slight, Some(shape))));
        // Cancel, or nothing open, changes nothing.
        let editor = Editor {
            host: Host::detached(),
            shared: Arc::new(Shared::default()),
            settings: Arc::new(crate::settings::Settings::default()),
        };
        editor.on("depth-slid", &[Value::Number(50.0)]).unwrap();
        *editor.shared.state() = Some((vec![[0; 6]], form));
        editor.on("depth-slid", &[Value::Number(50.0)]).unwrap();
        assert!(editor.shared.state().as_ref().unwrap().1.changed);
        editor.finish(false).unwrap();
        assert!(editor.shared.state().is_none());
    }
}
