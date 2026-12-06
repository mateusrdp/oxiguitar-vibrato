# Vibrato plugin

This plugin gives every vibrato in OxiGuitar its own depth and speed, and a little randomness so it doesn't sound like a machine. Without it, a vibrato is one fixed wobble, the same on every note of every song.

You get two tools on the palette, under Effects, **Vibrato** and **Wide Vibrato**, and a small window for each note's vibrato. When the song plays, each note's pitch moves the way its vibrato says. [How to use it](use-cases.md) walks through it.

## What a vibrato is

On a guitar, vibrato is the fretting hand pushing the string sideways and letting it back, again and again, while the note rings. Pushing a string raises its pitch, so the note goes up and comes back down, never below where it started. Three things make one vibrato different from another:

- **Depth**: how far up each push goes, in cents (a hundred cents is a semitone). A slight vibrato is a few tens of cents; a wide one a semitone or more.
- **Speed**: how many pushes a second. Five is a common speed: one push every 200 ms.
- **How even it is**: a hand never pushes exactly the same way twice. Each push goes a little further or less far, and comes a little sooner or later.

The whammy bar's vibrato is different: the bar moves the pitch both up and down around the note.

## Vibrato in a score

Tablature writes a vibrato as a wavy line after the note, a thin one for a slight vibrato and a thicker one for a wide one. That sign is part of the score: Guitar Pro, MusicXML and the other formats hold it, and OxiGuitar draws it with or without this plugin.

What the sign can't say is how deep, how fast and how even the vibrato is. This plugin adds that to each note. It is saved in the song's `.oxg` file beside it, since no score format has a place for it. A note with only the sign, as every file you open has, plays its kind's own vibrato: slight or wide.
