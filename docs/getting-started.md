# Getting started

## A package

An extension is a folder (its **package**), or a `.oroext` file, which is a zip of it:

```
manifest.json      who it is and what it asks for
extension.wasm     its code
assets/            optional: files it reads (oro.asset_read)
panels/            optional: .oropanel files for plugins
```

`manifest.json`:

```json
{
  "id": "com.you.thing",
  "name": "Thing",
  "version": "0.1.0",
  "author": "You",
  "license": "MIT",
  "description": "One or two sentences for Settings.",
  "api": 1,
  "permissions": ["ui", "project.read"]
}
```

- `id`: yours for good. Your domain backwards, then a name: lower-case letters, digits, dots
  and dashes. It names the extension's folder, its stored values and its session messages.
- `api`: the extension API you built for: `1`.
- `permissions`: any of `ui`, `project.read`, `project.edit`, `session`. Ask for what you use;
  the user sees the list. A request without its permission is refused, and your extension
  runs on.
- `button` (optional): a button of your own in Studio's top bar, beside the report button,
  while your extension runs: `"button": { "icon": "assets/icon.png", "command": 0, "tip":
  "What it does" }`. `icon` is a PNG in your package (at most 1 MB and 1024 px a side; draw it
  larger than it shows, Studio scales it down to the bar). `command` is which of your
  commands a click runs, counted from 0 in the order you add them; `tip` is what it says
  under the pointer (the command's title without one). Nothing in your module changes for it.

## In Rust

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
oroboro-studio-ext = { path = "path/to/OroboroStudioExtensionSDK/rust/oroboro-studio-ext" }

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
```

```bash
cargo build --release --target wasm32-unknown-unknown
```

The module is `target/wasm32-unknown-unknown/release/<your_crate>.wasm`. Copy it into the
package as `extension.wasm` (`examples/hello/build.sh` shows how).

You have the standard library's collections and strings. Files, threads, the clock and
`println!` do nothing in the sandbox: use [`asset`], [`now`] and [`log`] from the crate.

## In C

```bash
clang --target=wasm32 -O2 -nostdlib -ffreestanding -fno-builtin \
      -Wl,--no-entry -Wl,--export=oro_init -Wl,--export=oro_event \
      -o package/extension.wasm my_extension.c
```

Include `c/oro_ext.h`. There is no libc unless you bring one; Doom Deathmatch's
`doom/src/doom_ext.c` (in the OroboroStudioExtensions repository) has the few functions clang may ask for (`memcpy`, `memset`, `memmove`) and a small allocator
over the module's memory.

## How it runs

- Studio calls `oro_init` once, then `oro_event` for each event. One call at a time, on
  Studio's own thread: return quickly. A call has a budget of about a billion instructions; a
  module that goes past it, or traps, is stopped, and Studio says so.
- Your memory lasts while the extension is on. It is gone when the user switches it off, when
  Studio closes, or when you ask for `reload`. Keep what must last with `storage.set`.
- `Frame` events come every frame of Studio's while one of your views shows, or as often as
  you ask with `tick`.
- Draw only in a `Draw` event. Studio asks for one each frame a view shows.

## Views

```rust
let view = add_view("main", "My view", Place::Window, false)?;
show_view(view, true);
```

- `Place::Window`: a window inside Studio the user can move, resize and close.
- `Place::View`: your view is one more of Studio's views, beside Arrange, Mix and Edit. It
  has a button in the footer's row of views, and the Next view and Previous view keys (Tab and
  Shift+Tab unless the user chose others) step through it with the rest. Showing it brings it
  to the front; when you hide it, Studio shows the view it was on before. It never replaces the
  arranger: the user can always go to another view and come back.
- `keyboard: true`: the view takes the keyboard when clicked; Studio's shortcuts are off while
  it has it. **Esc always gives the keyboard back to Studio**, and you never see Esc. In a
  `Place::View` the Next view and Previous view keys stay Studio's too, so there is always a
  key that leaves: you never see those presses either (don't use Tab for something of your own).

Drawing is immediate: rectangles, lines, text and images, in points from the view's top left.
Use `theme(Color::...)` for colours and the view looks like Studio in any theme. There are no
widgets: a button is a rectangle you draw and a `Button` event you check against it
(`examples/hello` has one in thirty lines).

- `Place::Panel`: a panel in Studio's bottom area, above the detail panel, with a toggle of its
  own in the footer; the user drags its height. Panels named in the manifest's `panels` are
  there from the start.

## Devices

A device is an instrument, an audio effect or a note effect that the user puts in a track's
device chain, from the browser, like Studio's own. Declare it in the manifest (`devices`, with
its parameters; the `audio` permission) and implement it:

```rust
struct Gain { gain: f32 }

impl Device for Gain {
    fn new(_device: usize, _sample_rate: f64, _max_frames: usize) -> Self { Gain { gain: 1.0 } }
    fn param(&mut self, id: u32, value: f64) { if id == 0 { self.gain = value as f32 } }
    fn process(&mut self, block: &mut Block) {
        for x in block.left.iter_mut().chain(block.right.iter_mut()) { *x *= self.gain; }
    }
}

device!(Gain);
```

- Each device in a project is an instance of your module of its own, on Studio's audio
  thread: no requests, no drawing, no files once it plays. Allocate in `new`, never in
  `process` (its memory can't grow while it plays).
- A block has a fuel budget (4,000 a frame); a device that runs out, or panics, is bypassed and
  Studio says so. `oroext check` plays a block of each device and says what it took.
- Its parameters are Studio's: knobs, automation, macros, kept in the project. What else it
  must keep goes in its state (`device_state` from its card; `state()` when it starts).
- A `card` in the manifest lets your extension draw the device's card: `Event::Card`, with
  `Canvas::knob` for Studio's own knobs and `device_set` for your own controls
  (`examples/tremolo`). The same module has `extension!` for that and `device!` for the sound;
  a module that's only devices has `device!` alone (`examples/transpose`).

## Session messages

```rust
session_send(None, b"hello everyone")?;       // to all
session_send(Some(2), b"hello you")?;         // to the person with number 2
```

- A message reaches your extension on a Studio that has it switched on, as `Event::Message`.
  Other Studios drop it.
- Messages from one sender arrive in the order sent. They travel on the session's own
  encrypted connection, direct or through Oroboro's relay, as chat does.
- At most 16 KB a message and 512 KB a second.
- A message is **untrusted input**: check its length and contents before using it.

## Editing the project

With `project.edit` you run the same tools Studio's assistant uses: `project_tools()` lists
them with their JSON schemas, `project_tool(name, args)` runs one. Each run is one undo step,
labelled, and travels to everyone in a session like any edit. The result comes back as
`Event::Reply`.

## Checking, packing, installing

```bash
oroext check package          # loads it in the sandbox: commands, views, a test draw
oroext pack package           # com.you.thing-0.1.0.oroext
oroext install package        # or a .oroext
```

Users install a `.oroext` with **Settings > Extensions > Install…**. It is off until they
switch it on.

Where extensions live:

- Windows: `%APPDATA%\Oroboro\Oroboro Studio\extensions\<id>\`
- macOS: `~/Library/Application Support/Oroboro/Oroboro Studio/extensions/<id>/`
- Linux: `~/.local/share/Oroboro/Oroboro Studio/extensions/<id>/`

An extension's log lines (`log`) show in Settings > Extensions under "Its log".
