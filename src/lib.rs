// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! OxiGuitar's vibrato plugin (mateusrdp/oxiguitar#379): a vibrato with
//! its own depth and speed on every note, and a randomness that keeps it
//! from sounding mechanical. Everything about vibrato but the mark's sign
//! on the page, which is the score's own (every format keeps it).
//!
//! - `editor` is what the user sees: the palette's Vibrato and Wide
//!   Vibrato tools and the window they open.
//! - `shape` is what a note keeps, as this plugin's own data.
//! - `wave` turns a vibrato into a pitch curve; `perform` gives every note
//!   with a vibrato its curve as the song is played.
//! - `settings` is the randomness every vibrato without its own plays,
//!   and its window (Plugins > Vibrato…).
//! - `automation` runs the tools as told, without a window
//!   (mateusrdp/oxiguitar-ai#26).
//! - `ui/vibrato.slint` draws the windows.
//!
//! OxiGuitar knows none of this: it places the tools the manifest
//! declares, shows the plugin's windows, carries what the plugin keeps on
//! notes and saves it beside the score, and hands each track's notes to
//! the plugin to perform before they are played.

use std::sync::Arc;

use oxiguitar_plugin::score::Vibrato as Kind;
use oxiguitar_plugin::{
    Error, Host, Perform, Performer, PlayedNote, Plugin, Tool, TrackView, Ui, Value,
};

pub mod automation;
pub mod editor;
pub mod perform;
pub mod settings;
pub mod shape;
pub mod wave;

/// The plugin's id, under which it keeps its data on notes.
pub const ID: &str = "oxiguitar.vibrato";

/// The plugin.
#[derive(Debug)]
pub struct VibratoPlugin {
    slight: editor::MarkTool,
    wide: editor::MarkTool,
    editor: editor::Editor,
    settings: settings::SettingsTool,
    remove: automation::Remove,
}

impl Plugin for VibratoPlugin {
    fn start(host: Host) -> Result<VibratoPlugin, Error> {
        let shared = Arc::new(editor::Shared::default());
        let kept = Arc::new(settings::Settings::new(&host));
        let tool = |kind| editor::MarkTool {
            kind,
            host: host.clone(),
            shared: shared.clone(),
            settings: kept.clone(),
        };
        Ok(VibratoPlugin {
            slight: tool(Kind::Slight),
            wide: tool(Kind::Wide),
            editor: editor::Editor {
                host: host.clone(),
                shared: shared.clone(),
                settings: kept.clone(),
            },
            settings: settings::SettingsTool {
                host: host.clone(),
                settings: kept,
            },
            remove: automation::Remove { host },
        })
    }

    fn tool(&self, id: &str) -> Option<&dyn Tool> {
        match id {
            "vibrato" => Some(&self.slight),
            "wide" => Some(&self.wide),
            settings::WINDOW => Some(&self.settings),
            "remove" => Some(&self.remove),
            _ => None,
        }
    }

    fn performer(&self) -> Option<&dyn Performer> {
        Some(self)
    }

    fn ui(&self) -> Option<&dyn Ui> {
        Some(self)
    }
}

/// The two windows (`ui/vibrato.slint`).
impl Ui for VibratoPlugin {
    fn shown(&self, _view: &str, _track: Option<&TrackView>) -> Result<(), Error> {
        Ok(())
    }

    fn callback(&self, view: &str, callback: &str, args: Vec<Value>) -> Result<(), Error> {
        match (view, callback) {
            (editor::DIALOG, "ok" | "cancel") => {
                self.editor.finish(callback == "ok")?;
                self.editor.host.close_view(view)
            }
            (editor::DIALOG, _) => self.editor.on(callback, &args),
            (settings::WINDOW, "ok" | "cancel") => {
                self.settings.finish(callback == "ok")?;
                self.settings.host.close_view(view)
            }
            (settings::WINDOW, _) => self.settings.on(callback, &args),
            _ => Ok(()),
        }
    }

    /// A window closed by the user (its close button, Escape) forgets what
    /// it held, as Cancel does.
    fn closed(&self, view: &str, _accepted: bool) -> Result<(), Error> {
        match view {
            editor::DIALOG => self.editor.finish(false),
            settings::WINDOW => self.settings.finish(false),
            _ => Ok(()),
        }
    }
}

impl Performer for VibratoPlugin {
    fn perform(&self, track: &Perform) -> Result<Vec<PlayedNote>, Error> {
        Ok(perform::perform(track, self.settings.settings.kept()))
    }
}

oxiguitar_plugin::export_plugin!(VibratoPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = include_str!("../manifest.json");

    #[test]
    fn the_manifest_is_valid_for_the_plugin() {
        let problems =
            oxiguitar_plugin::check::<VibratoPlugin>(MANIFEST, env!("CARGO_PKG_VERSION"));
        assert!(problems.is_empty(), "{}", problems.join("; "));
    }

    fn plugin() -> VibratoPlugin {
        VibratoPlugin::start(Host::detached()).unwrap()
    }

    #[test]
    fn the_tools_and_the_views_are_the_manifest_s() {
        let p = plugin();
        for id in ["vibrato", "wide", "settings", "remove"] {
            assert!(p.tool(id).is_some(), "{id}");
        }
        assert!(p.tool("other").is_none());
        assert!(p.ui().is_some() && p.performer().is_some());
        assert_eq!(
            p.tool("vibrato").unwrap().run(None).unwrap(),
            "No score is open."
        );
    }

    fn component(name: &str) -> oxiguitar_plugin_test::UiComponent {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/vibrato.slint");
        let compiled = oxiguitar_plugin_test::compile_ui_file(&file).unwrap();
        compiled
            .components
            .into_iter()
            .find(|c| c.name == name)
            .unwrap()
    }

    /// The file compiles as OxiGuitar compiles it, with every property and
    /// callback the windows use.
    #[test]
    fn the_slint_file_has_what_the_windows_set_and_hear() {
        let window = component("VibratoWindow");
        let form = editor::Form::open(None, Kind::Slight);
        for (name, _) in editor::properties(&form, 1, 10.0) {
            assert!(window.properties.contains(&name), "{name}");
        }
        for name in [
            "kind-chosen",
            "depth-slid",
            "speed-slid",
            "randomness-slid",
            "default",
            "ok",
            "cancel",
        ] {
            assert!(window.callbacks.iter().any(|c| c == name), "{name}");
        }
        let settings = component("SettingsWindow");
        for (name, _) in settings::properties(10.0) {
            assert!(settings.properties.contains(&name), "{name}");
        }
        for name in ["randomness-slid", "default", "ok", "cancel"] {
            assert!(settings.callbacks.iter().any(|c| c == name), "{name}");
        }
    }
}
