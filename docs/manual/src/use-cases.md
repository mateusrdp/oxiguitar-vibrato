# How to use it

## Put a vibrato on a note

1. Put the caret on the note, or select the beats whose notes should all get it.
2. Click **Vibrato** (or **Wide Vibrato**) on the palette, under Effects. The Vibrato window opens on a slight (or wide) vibrato.
3. Move **Depth** and **Speed** until the drawing under them looks right. The drawing is one second of the vibrato: a column every 100 ms, the cents up the side.
4. Click **OK**. The wavy line appears after the note, and the note plays its vibrato.

Undo takes the whole change back in one step.

A note that already has a vibrato opens the window on it. Choose **Off** to take it away.

## Make it less even

Each push of a vibrato can wander a little: up to the **Randomness** in depth (10 % on a semitone: up to 10 cents more), and up to half of it in timing (every 200 ms, give or take 5 %). The issue that asked for this plugin gives exactly that example.

Every vibrato without a randomness of its own uses the plugin's: **Plugins → Vibrato…** sets it for every song, 10 % unless you change it. Move the Randomness slider in a note's window to give that note its own; **Default** makes it follow the plugin's again.

![The Vibrato window: the Randomness slider, with Default, OK and Cancel](images/vibrato-settings.png)

The wandering is the same every time you play the song, so what you hear is what the file says. Two notes, or the same note played again in a repeat, wander differently.

## Files from elsewhere

A Guitar Pro file's slight and wide vibratos play as this plugin's slight (40 cents, five and a half times a second) and wide (a semitone, every 200 ms) vibratos, with the plugin's randomness. The whammy bar's vibrato plays around the note, as deep and as fast as before, with the same randomness.

When you save a song in another format, the vibrato's sign goes with it. Depth, speed and randomness stay in the `.oxg` file beside the song.

## Without a window

Other plugins (such as the AI assistant) and OxiGuitar's command line can run the tools with options instead of the window. For example, `{"where": {"track": "Lead", "bars": [3, 4]}, "strings": [2], "depth": 80, "speed": 6}` on Vibrato puts that vibrato on every note of the second string in bars 3 and 4 of the track called Lead. A hidden tool, Remove Vibrato, takes vibratos off; Vibrato… takes `{"randomness": 15}`.
