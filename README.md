# oxiguitar-vibrato

The vibrato plugin for [OxiGuitar](https://github.com/mateusrdp/oxiguitar), a free, open-source guitar tablature and score viewer, editor and player for Windows, macOS and Linux. It gives every vibrato its own depth and speed, and a randomness that keeps it from sounding mechanical (mateusrdp/oxiguitar#379).

In plain words: a guitarist's vibrato pushes the string and lets it back, a little differently every time. Tabs only say "slight" or "wide". This plugin lets you say how deep, how fast and how even each note's vibrato is, and plays it that way. The [manual](https://mateusrdp.github.io/oxiguitar-vibrato/) shows how.

- Plugin file `vibrato.oxp`, id `oxiguitar.vibrato`, shown as **Vibrato**.
- **Two tools on the palette**, under Effects: **Vibrato** and **Wide Vibrato**. Each opens the **Vibrato window** for the caret's note or every note of the selected beats: the kind (Off, Slight, Wide), the **Depth** in cents, the **Speed** in pushes a second, the note's own **Randomness** (or the plugin's, with Default), and a drawing of one second of it. On a note without a vibrato the window opens on the kind you clicked, so OK adds it. One step for Undo.
- **Plugins → Vibrato…**: the randomness every vibrato without its own plays, 10 % to start with. With 10 %, each push goes up to 10 % deeper and comes up to 5 % sooner or later.
- **Played through each note's pitch curve** (the perform hook): the fretting hand's vibrato goes up from the note and back, the whammy bar's both ways, on top of any bend. The wandering is seeded by the note's place, so a song sounds the same every time it plays.
- **Files stay readable**: the slight and wide marks are the score's own, which every format keeps; the plugin's depth, speed and randomness go in the song's `.oxg` file. A file's plain slight and wide vibratos play the plugin's own slight (40 cents, 5.5 a second) and wide (a semitone every 200 ms).
- Automation: the tools take options (where, strings, depth, speed, randomness) for other plugins and the command line; a hidden Remove Vibrato takes vibratos off.

Needs OxiGuitar 1.0 or later and a sound plugin that plays pitch curves, such as the MIDI plugin.

## Install

The [manual's install page](https://mateusrdp.github.io/oxiguitar-vibrato/install.html) says how to install it on each system. On macOS, Homebrew installs it too, from [our tap](https://github.com/mateusrdp/homebrew-oxiguitar): `brew install --cask oxiguitar-vibrato`.

## Building

```sh
./build-oxp.sh
```

makes `dist/vibrato-VERSION-SYSTEM-ARCH.oxp` for the system it runs on. Copy it into OxiGuitar's plugins folder (the manual's Installing page).

## Testing

Every test, with one command (`--corpus DIR` adds your own files):

```sh
python3 scripts/test-all.py
```

## Licence

GPL-3.0-or-later. See LICENSE.
Contributions are welcome under the same terms; see
[CONTRIBUTING.md](CONTRIBUTING.md).
