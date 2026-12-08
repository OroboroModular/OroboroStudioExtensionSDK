# Changelog

## [Unreleased]

## [0.1.1] - 2026-12-08

- The macOS archive of `oroext`: the build for Apple silicon and Intel Macs passes its check (it
  read the two in one order only), so the release has it beside the Windows and Linux ones.

## [0.1.0] - 2026-12-07

- Doom Deathmatch moved out of the SDK, into a repository of its own: OroboroStudioExtensions,
  `doom/`, which builds it against the SDK cloned beside it. The SDK's files are MIT.
- `oroext` comes built, in the release's archives for Windows, macOS and Linux, beside the SDK's
  files, with a licence of its own (`bin/LICENSE.txt`: free to use, extensions you sell too).
  It has Oroboro Studio's sandbox built in, whose source isn't published; the SDK's source
  files stay MIT.
- **Devices**: an extension can bring instruments, audio effects and note effects that play in
  Studio's device chains (the manifest's `devices`, the new `audio` permission), each run on
  the audio thread in an instance of the module of its own: `oro_device_init`,
  `oro_device_process` and the optional `oro_device_param`, `_reset`, `_latency`, `_rest`;
  the imports `audio_in`, `audio_out`, `events_in`, `event_out`, `param`, `tempo`, `beat`,
  `playing`, `device_state`. Parameters are Studio's: automated, mapped to macros, kept in the
  project. A block has a fuel budget; a device that runs out is bypassed. docs/api.md, "Devices".
- **Cards**: a device can draw its own card (its `card` in the manifest, event 16), with Studio's
  own knobs where it asks (`draw_knob`), and set its parameters and state from it (`device.set`,
  `device.state`).
- **Panels**: a view of place `panel` stands in Studio's bottom area with a toggle in the footer;
  the manifest's `panels` are there from the start.
- The Rust crate: `Device`, `device!`, `Block`, `NoteEvent`, `note`, `device_set`,
  `device_state`, `state`, `Canvas::knob`, `Event::Card`, `Place::Panel`. `oro_ext.h`: the same
  for C.
- `oroext check` lists an extension's devices (their parameters, a block played and the fuel it
  took, their cards drawn) and panels.
- Examples: `examples/tremolo` (an audio effect with a card of its own) and
  `examples/transpose` (a note effect, and nothing else).
- Studio runs extensions on Windows, macOS and Linux, not on iPad (Apple doesn't allow code that
  comes after an app's review); the README said one build runs on every platform, iPad included.

- An extension's commands show in a menu of its own: Extensions > its name > its commands.
  Titles no longer need the extension's name in front.
- `view.show` with `shown: true` brings a view to the front when it is shown already too (as
  docs/api.md said; it did so only for a view that was hidden).
- Doom Deathmatch: the lobby's first person picks the map, from all 32, by a click or the arrow
  keys; the others see the pick. Its commands are Open the lobby (which never closes the view;
  the top bar's face runs it), Start the match and Close the lobby, and in a match Show the
  match and Leave the match.
- A manifest's `"button"`: a button of the extension's own in Studio's top bar, with its
  picture, that runs one of its commands (docs/getting-started.md). Doom Deathmatch has one:
  it opens the lobby.
- A view's second place is `view` (it was `arranger`): one more of Studio's views beside
  Arrange, Mix and Edit, in the footer's row and in the Next view / Previous view round, never
  in the arranger's place. Those two keys stay Studio's while such a view has the keyboard.
- Doom Deathmatch closes when a match ends (the time ran out, the others left, the one who
  started it closed it, the session ended) and Studio shows the view it was on. Tab goes on to
  Studio's other views; the map is M.
- The first version: extension API 1. Commands, views (a window, or a view beside Studio's own),
  events, the project's tools, session messages, stored values, package files.
- `oroboro-studio-ext`, the Rust crate; `oro_ext.h` for C; `oroext` (check, pack, install,
  where); the Hello example.
- Doom Deathmatch (`extensions/doom`): five-minute free-for-all matches between the people in
  a session, in a view of its own. PureDOOM with Freedoom: Phase 2.
