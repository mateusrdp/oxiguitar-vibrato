# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- **The SDK is at OxiGuitar's tag `v0.29.3`**, every crate of it on the same tag. Dependabot no longer proposes these crates: it moved them one at a time, which can't build.

### Security

- **serde_json 1.0.157** (RUSTSEC-2026-0649, RUSTSEC-2026-0650): a JSON value from untrusted input could overflow the stack, and a `RawValue` read from a map skipped validation.
- **serde 1.0.230**: the version we used (serde 1.0.229, with serde_core and serde_derive) was yanked from crates.io.

## [0.1.1] - 2026-12-07

### Added

- **The manifest names the manual** (mateusrdp/oxiguitar-ai#29): its new `manual` key gives the address of this plugin's manual, https://mateusrdp.github.io/oxiguitar-vibrato/, where OxiGuitar's AI assistant reads how to use the plugin. Older versions of OxiGuitar ignore the key. The SDK is at its tag, `v0.29.0` (plugin interface 3.3), whose manifest check knows the key; the plugin still asks for interface 3.2.

## [0.1.0] - 2026-12-06

### Added

- **The vibrato plugin** (mateusrdp/oxiguitar#379): every vibrato with its own depth (cents above the note) and speed (pushes a second), and a randomness that makes each push a little deeper and a little sooner or later, as a hand does. The palette's **Vibrato** and **Wide Vibrato** open a window with the kind, Depth, Speed, Randomness and a drawing of one second of it, for the caret's note or every selected note, in one Undo step. **Plugins → Vibrato…** sets the randomness every vibrato without its own plays (10 % to start with).
- Played through each note's pitch curve (the perform hook), on top of any bend: the fretting hand's vibrato goes up from the note, the whammy bar's both ways. The randomness is seeded by the note's place, so a song sounds the same every time.
- The slight and wide marks stay the score's own, so every format keeps them; depth, speed and randomness are kept on the note in the song's `.oxg` file. Plain marks from files play the plugin's slight and wide vibratos.
- Automation: the tools run with options (where, strings, depth, speed, randomness), and a hidden Remove Vibrato, for other plugins and the command line.
- Needs OxiGuitar 0.27.1 or later (plugin interface 3.2).
