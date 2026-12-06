# Architecture and strategy

The plugin keeps everything about vibrato except the wavy line on the page, which belongs to the score. It works through three of OxiGuitar's plugin hooks: tools on the palette, windows, and the **perform** hook, which hands the plugin each track's notes before they are played and takes them back changed.

## What a note keeps

The score's own vibrato mark (slight or wide) says that a note has a vibrato. The plugin's data on the note says how it is played:

```json
{"depth": 100, "speed": 5, "randomness": 10}
```

`depth` in cents, `speed` in pushes a second, and `randomness` in percent only when the note has its own. A note whose vibrato is its kind's own keeps no data. Data on a note without the mark is ignored: the mark was taken off somewhere else, such as the Note tab.

## Playing it

Instruments take a note's pitch as a curve: points of time and cents, with straight lines between them. Bends, slides and the whammy bar already arrive that way. For every note with a vibrato, the plugin draws its vibrato as more points (sixteen to a push) and adds them on top of the curve the note already had. Then it clears the vibrato bits the note carried, so the instrument doesn't add a wobble of its own on top.

Each push goes from the note up to the depth and back down. It reaches full depth over the note's first 0.1 s, as a hand settles into it. With randomness `r`, each push is up to `r` deeper and up to `r / 2` longer or shorter. A generator seeded by the note's place in the song picks those amounts, so the same note sounds the same each time, and a note played again in a repeat wanders its own way.

The whammy bar's vibrato goes both ways around the note: 30 cents each way five and a half times a second for a slight one, 60 cents each way four and a half times a second for a wide one, as OxiGuitar's MIDI plugin played it before.

The plugin asks OxiGuitar for every beat of the track (`performs_every_beat`), since a note's mark and data are on the beat's notes, and a beat with only notes isn't one OxiGuitar would otherwise pass on.

## Why a plugin

OxiGuitar's core keeps reading, writing and drawing the vibrato marks, so files open and save the same with or without the plugin. Everything about how a vibrato sounds lives here, where it can grow without touching the core.
