# Oroboro Studio Extension SDK

Build **extensions** for Oroboro Studio: add commands and menu items, windows and views (a
view can stand beside Studio's own Arrange, Mix and Edit) and panels in its bottom area, make
**devices** (instruments, audio effects and note effects that play in tracks' device chains,
with cards they draw themselves), react to the project, the transport and the session, edit
the project through Studio's own undoable tools, and talk to your extension on the other
Studios of a multiplayer session.

An extension is a **WebAssembly module**. Studio runs it in a sandbox: it reaches Studio only
through this SDK's API, and can't touch files, the network or other programs. One build runs
on Windows, macOS and Linux. Not on iPad: Studio there runs no extensions (Apple doesn't allow
code that comes after an app's review).

## Quick start (Rust)

```bash
rustup target add wasm32-unknown-unknown
cd examples/hello
sh build.sh                         # builds package/extension.wasm
oroext check package                # loads it in Studio's sandbox, lists what it adds
oroext install package              # into your extensions folder
```

In Studio: **Settings > Extensions > Look again**, switch **Hello** on, then pick
**Open the window** from the project menu's **Extensions > Hello**.

`oroext` is the SDK's command-line tool. Download the archive for your computer from the
[releases](https://github.com/OroboroModular/OroboroStudioExtensionSDK/releases) (Windows,
macOS or Linux; x86-64 or ARM64, the Mac's one for both), and put its `bin` folder on your
`PATH`. It checks an extension in Oroboro Studio's own sandbox, which is built into it, so
what it says is what Studio will do.

```rust
use oroboro_studio_ext::*;

struct Hello { command: usize }

impl Extension for Hello {
    fn init() -> Self {
        Hello { command: add_command("hello", "Say hello").unwrap_or(0) }
    }
    fn event(&mut self, event: Event) {
        if let Event::Command(c) = event {
            if c == self.command { toast("Hello from an extension"); }
        }
    }
}

extension!(Hello);
```

C works too: [c/oro_ext.h](c/oro_ext.h) is the whole API. Doom Deathmatch is a large extension
written with it: [`doom/`](https://github.com/OroboroModular/OroboroStudioExtensions/tree/main/doom)
in [OroboroStudioExtensions](https://github.com/OroboroModular/OroboroStudioExtensions),
Oroboro's own extensions.

### A device

An audio effect, an instrument or a note effect, declared in the manifest (`devices`, with its
parameters) and run on Studio's audio thread, an instance of the module each:

```rust
use oroboro_studio_ext::*;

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

[examples/tremolo](examples/tremolo) is an audio effect with a card of its own (Studio's knobs
and its own drawing), [examples/transpose](examples/transpose) a note effect.

## What an extension can do

| | Permission |
|---|---|
| Add commands, in a menu of its own under Extensions | none |
| Hear events: frames, the project changed, the transport, the session | none |
| Keep its own settings; read its package's files | none |
| Show views: a window, or a view beside Arrange, Mix and Edit; get keys and the pointer there | `ui` |
| Read the open project | `project.read` |
| Change the project with Studio's tools, each change an undo step | `project.edit` |
| Send messages to itself on the other Studios of a session | `session` |
| Devices of its own: instruments, audio effects, note effects; their cards | `audio` (cards: `ui` too) |
| Panels in Studio's bottom area, with a toggle each in the footer | `ui` |
| Carry device panels for plugins (`panels/`, see OroboroStudioPluginPanelSDK) | none |

It can't open files, reach the network, start programs or run code outside the sandbox. The
user sees the permissions before switching it on. [docs/security.md](docs/security.md) has the
trust model.

## Examples

- [examples/hello](examples/hello): Rust; commands, a window, a session message.
- [examples/tremolo](examples/tremolo): Rust; a device, an audio effect with a card of its own.
- [examples/transpose](examples/transpose): Rust; a device, a note effect and nothing else.
- [Doom Deathmatch](https://github.com/OroboroModular/OroboroStudioExtensions/tree/main/doom),
  `doom/` in [OroboroStudioExtensions](https://github.com/OroboroModular/OroboroStudioExtensions):
  C, GPL-2.0; a large extension with a view of its own beside Arrange, Mix and Edit, a button
  in the top bar, its package's files read as assets, and its network play as session messages.

## What's inside

```
bin/oroext                the command-line tool: check, pack, install (in the release archives)
docs/                     the guides
rust/oroboro-studio-ext/  the Rust crate for extensions
c/oro_ext.h               the API for C
examples/hello/           an example in Rust: commands, a window, a session message
examples/tremolo/         a device in Rust: an audio effect with a card of its own
examples/transpose/       a device in Rust: a note effect, nothing else
```

## Guides

1. [Getting started](docs/getting-started.md)
2. [The API](docs/api.md)
3. [Security and trust](docs/security.md)

## Versions

This is extension API 1 (`"api": 1` in a manifest). API 1 only gains requests and events, so
an extension built today keeps working. A change that would break extensions makes API 2, and
Studio keeps running API 1 extensions. See [CHANGELOG.md](CHANGELOG.md).

## Licence

The SDK's source files are MIT: see [LICENSE](LICENSE). The `oroext` program in the release
archives' `bin/` has a licence of its own, `bin/LICENSE.txt`: it's free to use, including for
extensions you sell. It has Oroboro Studio's extension sandbox built in, whose source isn't
published. What you make with the SDK is yours.
