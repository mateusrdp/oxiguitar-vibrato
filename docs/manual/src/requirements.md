# Requirements and assumptions

## Requirements

- OxiGuitar 0.27.1 or later (plugin interface 3.2). See [the OxiGuitar manual](https://mateusrdp.github.io/oxiguitar/).
- Windows, macOS or Linux.
- A sound plugin that plays notes' pitch curves, such as OxiGuitar's MIDI plugin.

## Assumptions

- A fretting hand's vibrato only goes up from the note; the whammy bar's goes both ways.
- Depth, speed and randomness live only in the `.oxg` file. If you send the song to someone without that file, they get the slight and wide marks and not your settings.
- A vibrato carried over a tie plays the first note's data. A vibrato marked only on a later note of a tie plays its kind's own.
