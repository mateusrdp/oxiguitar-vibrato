// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The plugin's setting, the randomness every vibrato without its own
//! plays (mateusrdp/oxiguitar#379: "the randomness should be a global
//! setting"), kept in the plugin's settings under `oxiguitar.vibrato`:
//!
//! ```json
//! {"randomness": 10}
//! ```
//!
//! in percent; missing or unreadable, 10. Its window (`SettingsWindow` in
//! `ui/vibrato.slint`), opened by Plugins > Vibrato…, has one slider: OK
//! keeps it, Cancel forgets it. Kept, OxiGuitar plays the song again with
//! it (a performer's settings are part of the sound).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use oxiguitar_plugin::serde_json::{Map, Value as Json, json};
use oxiguitar_plugin::{Error, Host, Tool, Value};

use crate::shape::RANDOMNESS;

/// The window's id in the manifest.
pub const WINDOW: &str = "settings";

/// The randomness when none was set, in percent.
pub const DEFAULT: f64 = 10.0;

const KEY: &str = "randomness";

/// A randomness as kept: a whole percent, within [`RANDOMNESS`].
pub fn randomness(value: f64) -> f64 {
    if value.is_finite() {
        value.round().clamp(RANDOMNESS.0, RANDOMNESS.1)
    } else {
        DEFAULT
    }
}

/// The randomness in the plugin's settings `map`.
pub fn from_map(map: &Map<String, Json>) -> f64 {
    map.get(KEY)
        .and_then(Json::as_f64)
        .map_or(DEFAULT, randomness)
}

/// The randomness every vibrato plays, and the one the open window edits.
#[derive(Debug, Default)]
pub struct Settings {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    kept: f64,
    draft: Option<f64>,
}

impl Settings {
    /// The setting, as the plugin's settings have it.
    pub fn new(host: &Host) -> Settings {
        Settings {
            state: Mutex::new(State {
                kept: from_map(&host.settings().unwrap_or_default()),
                draft: None,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The randomness the song plays, in percent.
    pub fn kept(&self) -> f64 {
        self.state().kept
    }

    /// Keeps `r` in the plugin's settings, keeping keys a later version
    /// added.
    pub fn keep(&self, host: &Host, r: f64) -> Result<(), Error> {
        let r = randomness(r);
        if r == self.kept() {
            return Ok(());
        }
        let mut map = host.settings().unwrap_or_default();
        map.insert(KEY.into(), json!(r));
        host.set_settings(&map)?;
        self.state().kept = r;
        Ok(())
    }
}

/// What the window shows for `r`.
pub fn properties(r: f64) -> Vec<(String, Value)> {
    vec![
        ("randomness".into(), Value::Number(r)),
        ("randomness-minimum".into(), Value::Number(RANDOMNESS.0)),
        ("randomness-maximum".into(), Value::Number(RANDOMNESS.1)),
        ("randomness-text".into(), Value::String(format!("{r:.0} %"))),
        ("can-reset".into(), Value::Bool(r != DEFAULT)),
    ]
}

/// The tool Vibrato…, which opens the window.
#[derive(Debug)]
pub struct SettingsTool {
    /// The host.
    pub host: Host,
    /// The setting it edits.
    pub settings: Arc<Settings>,
}

impl Tool for SettingsTool {
    /// From its menu, the window; run as told, the randomness given
    /// (`crate::automation::settings`).
    fn run(&self, options: Option<&Json>) -> Result<String, Error> {
        if let Some(options) = options {
            return crate::automation::settings(&self.host, &self.settings, options);
        }
        let kept = {
            let mut s = self.settings.state();
            s.draft = Some(s.kept);
            s.kept
        };
        self.host.set_view(WINDOW, properties(kept))?;
        self.host.show_view(WINDOW)?;
        Ok(String::new())
    }
}

impl SettingsTool {
    /// A callback of the window but OK and Cancel: the slider moved, or
    /// Default.
    pub fn on(&self, callback: &str, args: &[Value]) -> Result<(), Error> {
        let now = {
            let mut s = self.settings.state();
            if s.draft.is_none() {
                return Ok(());
            }
            let now = match (callback, args.first()) {
                ("randomness-slid", Some(Value::Number(n))) => randomness(*n),
                ("default", _) => DEFAULT,
                _ => return Ok(()),
            };
            s.draft = Some(now);
            now
        };
        self.host.set_view(WINDOW, properties(now))
    }

    /// OK (`keep`) keeps the window's randomness; Cancel, or the window
    /// closed, forgets it.
    pub fn finish(&self, keep: bool) -> Result<(), Error> {
        let Some(draft) = self.settings.state().draft.take() else {
            return Ok(());
        };
        if keep {
            self.settings.keep(&self.host, draft)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiguitar_plugin::Value as V;

    fn map(text: &str) -> Map<String, Json> {
        oxiguitar_plugin::serde_json::from_str(text).unwrap_or_default()
    }

    #[test]
    fn missing_or_unreadable_is_ten_percent_and_values_stay_in_range() {
        for text in ["", "{}", "[1]", r#"{"randomness": "x"}"#] {
            assert_eq!(from_map(&map(text)), DEFAULT, "{text}");
        }
        assert_eq!(from_map(&map(r#"{"randomness": 12.6}"#)), 13.0);
        assert_eq!(from_map(&map(r#"{"randomness": 400}"#)), 50.0);
        assert_eq!(randomness(-3.0), 0.0);
    }

    #[test]
    fn the_window_slides_sets_back_and_cancel_forgets() {
        let tool = SettingsTool {
            host: Host::detached(),
            settings: Arc::new(Settings::default()),
        };
        // Nothing open: nothing happens.
        tool.on("randomness-slid", &[V::Number(30.0)]).unwrap();
        assert_eq!(tool.settings.state().draft, None);
        tool.settings.state().draft = Some(DEFAULT);
        tool.on("randomness-slid", &[V::Number(30.4)]).unwrap();
        assert_eq!(tool.settings.state().draft, Some(30.0));
        let p = properties(30.0);
        assert!(p.contains(&("randomness-text".into(), V::String("30 %".into()))));
        assert!(p.contains(&("can-reset".into(), V::Bool(true))));
        tool.on("default", &[]).unwrap();
        assert_eq!(tool.settings.state().draft, Some(DEFAULT));
        tool.finish(false).unwrap();
        assert_eq!(tool.settings.state().draft, None);
        assert_eq!(tool.settings.kept(), 0.0);
    }
}
