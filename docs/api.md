# The API (extension API 1)

Studio and an extension agree on three things: what the module exports, what it imports, and
the JSON requests. The Rust crate and `oro_ext.h` wrap all of it.

## Exports

| Export | |
|---|---|
| `memory` | The module's memory |
| `oro_init()` | Called once after loading |
| `oro_event(kind, a, b, c)` | Called for each event; all four are 32-bit integers |

An extension with devices also exports the device functions (below, "Devices"); `oro_init` and
`oro_event` are optional then (a module that is only devices has neither).

## Events

| Kind | | `a` | `b` | `c` | Data |
|---|---|---|---|---|---|
| 1 | Frame | ms since the last | | | |
| 2 | Draw | view | width | height | |
| 3 | Command | command | | | |
| 4 | Key | key | 1 down, 0 up | modifiers | |
| 5 | Text | | | | UTF-8 typed |
| 6 | Pointer | view | x | y | |
| 7 | Button | view | 0 primary, 1 secondary, 2 middle | 1 down, 0 up | |
| 8 | Scroll | view | sideways | up and down | |
| 9 | Message | sender's number | length | | the bytes |
| 10 | Session | | | | |
| 11 | Project | 1: another project | | | |
| 12 | Transport | 1 playing | | | JSON `{playing, beat, tempo}` |
| 13 | Reply | request | 1 ok, 0 failed | | the result's text |
| 14 | Shown | view | 1 shown, 0 hidden | | |
| 15 | Focus | view | 1 has the keyboard | | |
| 16 | Card | card (`CARD_BASE` + its number) | width | height | JSON (below, "Cards") |

A device card's number in events (Pointer, Button, Scroll, Card) is `CARD_BASE` (1048576,
`1 << 20`) and up, so it is never a view's.

Ignore kinds you don't know: later Studios add some.

**Keys.** Letters and digits are their ASCII codes (`'A'`..`'Z'`, `'0'`..`'9'`), space is 32.
Left 256, Right 257, Up 258, Down 259, Enter 260, Tab 262, Backspace 263, Shift 264, Ctrl 265,
Alt 266, Delete 267, Home 268, End 269, Page Up 270, Page Down 271, F1 to F12 290 to 301.
Shift, Ctrl and Alt come as keys of their own when pressed and released. Esc never comes: it
gives the keyboard back to Studio. In a view of place `view`, the user's Next view and Previous
view keys (Tab and Shift+Tab by default) never come either: they go on to Studio's other views. Modifiers: Shift 1, Ctrl 2, Alt 4, Command 8.

## Imports (module `oro`)

Pointers and lengths are into the module's memory.

| Function | |
|---|---|
| `log(ptr, len)` | A line for Studio's log |
| `call(ptr, len) -> len` | A JSON request (below); returns the answer's length |
| `reply(ptr, cap) -> len` | Copies the last answer |
| `event_data(ptr, cap) -> len` | Copies the current event's data; returns its whole length |
| `now() -> f64` | Milliseconds since the extension started |
| `session_send(to, ptr, len) -> code` | `to`: a person's number, or -1 for all. 0 sent, -1 no session, -2 no permission, -3 too big, -4 too many |
| `asset_size(ptr, len) -> size` | A file of `assets/` by name; -1: none |
| `asset_read(ptr, len, offset, out, n) -> n` | Reads from it |
| `draw_rect(x, y, w, h, rgba, radius, stroke)` | `stroke` 0: filled; else an outline that thick |
| `draw_line(x1, y1, x2, y2, rgba, width)` | |
| `draw_text(x, y, size, rgba, align, ptr, len)` | `align`: 0 left, 1 centre, 2 right; `y` is the text's top |
| `draw_image(x, y, w, h, ptr, iw, ih, smooth)` | RGBA8, `iw` by `ih` (at most 2048 a side), into the rectangle |
| `theme_color(index) -> rgba` | Studio's colours |
| `draw_knob(x, y, w, h, param, ptr, len)` | Studio's own knob for one of the device's parameters, in a card (a Card event) only; the label (empty: the parameter's name) |

Coordinates are `f32` points; colours are `0xRRGGBBAA`. The `draw_*` calls do nothing outside
a Draw event. At most 20,000 of them a frame.

**Theme colours:** 0 background, 1 panel, 2 raised, 3 line, 4 text, 5 dim text, 6 faint text,
7 accent, 8 good, 9 warning, 10 bad.

## Requests (`oro.call`)

A request is `{"op": "...", ...}`. The answer is `{"ok": value}` or `{"error": "why"}`.

| `op` | Fields | Answer | Permission |
|---|---|---|---|
| `studio.info` | | `{api, studio}` | |
| `command.add` | `id`, `title` | `{command}` | |
| `view.add` | `id`, `title`, `place` (`window`, `view` or `panel`), `keyboard`, `width`, `height` | `{view}` | `ui` |
| `view.show` | `view`, `shown` | | `ui` |
| `toast` | `text`, `kind` (`info`, `ok`, `error`) | | |
| `tick` | `hz` (0 to 60) | | |
| `reload` | | | |
| `storage.get` | `key` | the value, or `null` | |
| `storage.set` | `key`, `value` (`null` removes) | | |
| `session.info` | | `{joined, me, people: [{name, number}]}` | |
| `project.read` | | the project (below), or `null` | `project.read` |
| `project.tools` | | `[{name, description, input}]` | `project.edit` |
| `project.tool` | `name`, `args` | `{request}`; the result comes as a Reply event | `project.edit` |
| `device.set` | `card`, `param`, `value`, `done` | `{value}` (as Studio took it, within its range) | `audio` |
| `device.state` | `card`, `state` (base64, at most 1 MB) | | `audio` |

- The same `id` in `command.add` or `view.add` again changes that command or view.
- Commands show in a menu of the extension's own: the project menu > Extensions > the
  extension's name. So a title says what the command does, without the extension's name.
- A view of place `view` stands beside Studio's Arrange, Mix and Edit while shown: in the
  footer's row of views and in the round the Next view and Previous view keys step through.
  `view.show` with `shown: true` brings it to the front, shown already or not; hidden, it
  leaves the row and Studio shows the view it was on. While it isn't in front it gets no Draw
  or Frame events (ask for `tick` if it must keep running).
- `reload`: once the current call returns, Studio loads the module afresh. Its memory starts
  clean; its stored values stay. Use it to restart heavy state (Doom Deathmatch reloads between
  the lobby and a match).
- `storage`: JSON values by key, at most 1 MB in all, kept in a file of Studio's that outlives
  it. Removed when the user removes the extension.
- `session.info`: `me` is your number; the host is 0. Outside a session, `joined` is false.
- A view of place `panel` stands in Studio's bottom area, with a toggle of its own in the footer
  (its title), its height dragged by the user and kept. The manifest's `panels` are panels from
  the start (views 0, 1 … in their order, before any `view.add`). A panel gets Draw and Frame
  events while it shows, and Shown when the footer shows or hides it.
- `device.set` sets a parameter of the device whose card it is: heard at once; with `done`
  (the default), kept in the project as one undo step. While dragging, send `done: false`, and
  `true` once at the end. `device.state` replaces what the device keeps besides its parameters:
  one undo step; the device starts afresh with it. Both reach everyone in a session.

### `project.read`

```json
{
  "name": "My song", "tempo": 140.0, "length_beats": 256.0,
  "playing": false, "position": 0.0,
  "tracks": [
    { "id": "id12", "name": "Lead", "depth": 0, "parent": null, "group": false, "clips": 4,
      "devices": [ { "id": "id13", "name": "Oroboro Synth", "plugin": "space.oroboro.synth" } ] }
  ]
}
```

For more than this, `project.tools` lists the tools that read as well as the ones that edit
(notes, clips, devices, automation): they are the assistant's.

## Devices

An extension's manifest declares its devices (needs the `audio` permission):

```json
"devices": [{
  "id": "tremolo", "name": "Tremolo", "role": "effect",
  "description": "A level that swings",
  "params": [
    {"id": 0, "name": "Rate", "min": 0.1, "max": 20, "default": 4, "unit": "hz", "scale": "log"},
    {"id": 1, "name": "Depth", "min": 0, "max": 100, "default": 50, "unit": "percent"},
    {"id": 2, "name": "Shape", "min": 0, "max": 1, "default": 0, "unit": "choice", "labels": ["Sine", "Square"]}
  ],
  "card": {"width": 300}
}],
"panels": [{"id": "scope", "title": "Scope", "height": 180}]
```

- **`role`:** `instrument` (notes in, sound out: what it writes is added to the track's sound),
  `effect` (sound in, sound out), `note` (notes in, notes out; the track's sound passes it by).
- **`params`:** a number each (0 to 65535, pinned: the project keeps values and automation by
  it), a name, a plain range and default. `unit`: `db` (with `off_at_min`, the lowest is
  silence), `hz`, `percent`, `pan` (-100 to 100), `seconds`, `switch` (0 or 1), `choice` (one of
  `labels`, 0 to their count less one), or any other word as the number's unit (with
  `decimals`, `whole`). `scale`: `linear` or `log` (min over 0). Studio shows them on knobs,
  automates them, maps them to macros and modulators, keeps them in the project.
- **`card`** (needs `ui`): the extension draws the device's card, this wide (Studio's are 200 to
  520). Without it, the card is Studio's knobs.
- **In a project** the device is a `ClapPlugin` of the id `oroext:<extension>/<device>` with
  its values and state in the plugin's state. Another DAW shows a plugin it hasn't got.
  Studio without the extension (not installed, switched off, an iPad) keeps it, silent, and
  says why.

### What the module exports

Studio makes an instance of the module for each device in a project (its own memory, its own
globals) and calls, on its audio thread:

| Export | |
|---|---|
| `oro_device_init(device, sample_rate: f64, max_frames) -> i32` | Make device number `device` (its place in `devices`); 0: ready. Allocate here everything it will need |
| `oro_device_process(frames)` | A block, or part of one (a block is cut where parameters change and notes come; at most `max_frames`) |
| `oro_device_param(id, value: f64)` | Optional: a parameter's new value (plain). All of them come once after init |
| `oro_device_reset()` | Optional: back to silence, parameters kept |
| `oro_device_latency() -> frames` | Optional, asked once: how late its sound comes out |
| `oro_device_rest() -> i32` | Optional, after each block: 1 when silence in gives silence out now, so Studio may let it sleep. Without it, it never sleeps |

Before it plays, Studio warms it up on a block of silence and resets it.

### What it imports, while it plays

| Function | |
|---|---|
| `audio_in(channel, ptr, frames) -> frames` | The block's sound as it came (channel 0 left, 1 right), as `f32`. An effect's; 0 for the others |
| `audio_out(channel, ptr, frames) -> frames` | Its sound out: an effect's replaces the block's, an instrument's is added to the track's. A channel not written: an effect's passes as it came, an instrument's is silent |
| `events_in(ptr, cap) -> count` | The block's notes and controllers (up to `cap`), 12 bytes each; returns how many there are |
| `event_out(frame, kind, channel, key, value: f32) -> i32` | A note effect's note out at its frame: 0 sent, -1 not (no room, or not a note effect) |
| `param(id) -> f64` | A parameter's value now |
| `tempo() -> f64`, `beat() -> f64`, `playing() -> i32` | The song's tempo, where it is at the block's first frame (beats), whether it plays |
| `device_state(ptr, cap) -> len` | What it keeps besides its parameters (its card sets it) |
| `now() -> f64` | The milliseconds of sound it has processed (not the time of day) |
| `log(ptr, len)` | Kept while it starts; nothing once it plays |
| `asset_size`, `asset_read` | Its package's files, while it starts only |

A note record (little-endian): `frame` u32, `kind` u8, `channel` u8, `key` u8, a byte unused,
`value` f32. Kinds: 1 note on (`value` velocity 0..1), 2 note off, 3 a note's tuning (semitones),
4 a note's pressure (0..1), 5 the channel's bend (-1..1), 6 the channel's pressure (0..1),
7 a controller (`key` its number, `value` 0..1), 8 every note off. At most 1024 a block, in and
out. The views' imports (`call`, the drawing) do nothing in a device.

### The rules it plays by

- **Nothing allocates while it plays.** Its memory can't grow then: `memory.grow` gives -1 (a
  Rust allocator panics, a C one returns null). Make your buffers in `oro_device_init`.
- **Fuel:** each call has 25,000 plus 4,000 a frame (1,049,000 for 256 frames: about 0.75 ms of
  a fast computer's time). One that runs out, or traps, is stopped and bypassed until the project
  makes it anew: an instrument silent, an effect's sound as it came, a note effect's notes as
  they came. Studio says so on its card and in a message. `oroext check` says what a block took.
- **Deterministic:** it hears only the project (its parameters and state, its notes, the
  transport), so every Studio in a session that has the extension plays it the same. Keep it
  so: no randomness you didn't seed from the project.

### Cards

With a `card`, Studio sends the extension (its instance on the UI thread, not one that plays)
event 16 to draw it, with JSON:

```json
{"card": 1048576, "device": "tremolo", "id": "id42", "track": "Lead",
 "values": {"0": 4.0, "1": 50.0, "2": 0.0}, "state": "", "stopped": null, "enabled": true}
```

`values` are the parameters now (moved live too), `state` what the device keeps (base64),
`stopped` why it was stopped (or `null`). It draws as a view does, plus `draw_knob` for Studio's
own knobs. The pointer over the card comes as Pointer, Button and Scroll events under the card's
number; `device.set` and `device.state` change the device. A card draws only inside itself.

## Limits

| | |
|---|---|
| Instructions a call (about) | 1.5 billion; `oro_init`: 40 billion |
| A session message | 16 KB; 512 KB a second |
| Draw calls a frame | 20,000 |
| An image | 2048 by 2048 |
| Stored values | 1 MB |
| Commands; views | 64; 16 |
| Devices an extension; parameters a device | 32; 256 |
| Fuel a device's call | 25,000 + 4,000 a frame |
| A note effect's or instrument's notes a block | 1,024 |
| A device's state | 1 MB |
| A package, unpacked | 512 MB |
