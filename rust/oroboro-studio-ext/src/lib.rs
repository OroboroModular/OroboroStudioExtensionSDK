//! Write Oroboro Studio extensions in Rust.
//!
//! An extension is a WebAssembly module (`cargo build --target wasm32-unknown-unknown
//! --release`, crate type `cdylib`) that Studio runs in a sandbox. Implement [`Extension`] and
//! name your type in [`extension!`]:
//!
//! ```ignore
//! use oroboro_studio_ext::*;
//!
//! struct Hello { command: usize }
//!
//! impl Extension for Hello {
//!     fn init() -> Self {
//!         Hello { command: add_command("hello", "Say hello").unwrap_or(0) }
//!     }
//!     fn event(&mut self, event: Event) {
//!         if let Event::Command(c) = event {
//!             if c == self.command { toast("Hello from an extension"); }
//!         }
//!     }
//! }
//!
//! extension!(Hello);
//! ```
//!
//! Everything Studio offers is a function of this crate. There is nothing else: no files, no
//! network, no threads, no clock but [`now`]. `docs/api.md` describes each request.
//!
//! **Devices** (instruments, audio effects, note effects in tracks' device chains: the manifest's
//! `devices`, the `audio` permission): implement [`Device`] and name your type in [`device!`].
//! Each device in a project runs in an instance of the module of its own, on the audio thread:
//! allocate what it needs in [`Device::new`], never in [`Device::process`].
//!
//! ```ignore
//! use oroboro_studio_ext::*;
//!
//! struct Gain { gain: f32 }
//!
//! impl Device for Gain {
//!     fn new(_device: usize, _sample_rate: f64, _max_frames: usize) -> Self { Gain { gain: 1.0 } }
//!     fn param(&mut self, id: u32, value: f64) { if id == 0 { self.gain = value as f32 } }
//!     fn process(&mut self, block: &mut Block) {
//!         for x in block.left.iter_mut().chain(block.right.iter_mut()) { *x *= self.gain; }
//!     }
//! }
//!
//! device!(Gain);
//! ```
//!
//! The crate has no dependencies. Requests and answers are JSON text; bring `serde_json` if you
//! want to take answers apart, or use [`json_field`] for the simple cases.

use std::fmt::Write as _;

/// The extension API this crate speaks.
pub const API: u32 = 1;

mod sys {
    #[link(wasm_import_module = "oro")]
    extern "C" {
        pub fn log(ptr: *const u8, len: i32);
        pub fn call(ptr: *const u8, len: i32) -> i32;
        pub fn reply(ptr: *mut u8, cap: i32) -> i32;
        pub fn event_data(ptr: *mut u8, cap: i32) -> i32;
        pub fn now() -> f64;
        pub fn session_send(to: i32, ptr: *const u8, len: i32) -> i32;
        pub fn asset_size(ptr: *const u8, len: i32) -> i32;
        pub fn asset_read(ptr: *const u8, len: i32, offset: i32, out: *mut u8, n: i32) -> i32;
        pub fn draw_rect(x: f32, y: f32, w: f32, h: f32, rgba: u32, radius: f32, stroke: f32);
        pub fn draw_line(x1: f32, y1: f32, x2: f32, y2: f32, rgba: u32, width: f32);
        pub fn draw_text(x: f32, y: f32, size: f32, rgba: u32, align: i32, ptr: *const u8, len: i32);
        pub fn draw_image(x: f32, y: f32, w: f32, h: f32, ptr: *const u8, iw: i32, ih: i32, smooth: i32);
        pub fn theme_color(index: i32) -> u32;
        pub fn draw_knob(x: f32, y: f32, w: f32, h: f32, param: i32, ptr: *const u8, len: i32);
        // a device's, while it plays
        pub fn audio_in(channel: i32, ptr: *mut f32, frames: i32) -> i32;
        pub fn audio_out(channel: i32, ptr: *const f32, frames: i32) -> i32;
        pub fn events_in(ptr: *mut u8, cap: i32) -> i32;
        pub fn event_out(frame: i32, kind: i32, channel: i32, key: i32, value: f32) -> i32;
        pub fn param(id: i32) -> f64;
        pub fn tempo() -> f64;
        pub fn beat() -> f64;
        pub fn playing() -> i32;
        pub fn device_state(ptr: *mut u8, cap: i32) -> i32;
    }
}

/// Your extension. Studio calls it on its own thread, one call at a time.
pub trait Extension: 'static {
    /// Once, when Studio loads the extension (at start, when it is switched on, after
    /// [`reload`]): add your commands and views here.
    fn init() -> Self;
    /// Something happened.
    fn event(&mut self, event: Event);
}

/// What Studio tells an extension.
#[derive(Debug)]
pub enum Event {
    /// A frame of Studio's, while a view of yours shows or you asked for ticks ([`tick`]).
    Frame { ms: u32 },
    /// Draw a view now, on this canvas.
    Draw { view: usize, canvas: Canvas },
    /// One of your commands was picked.
    Command(usize),
    /// A key, while a view of yours has the keyboard. Letters and digits are their ASCII codes
    /// (`b'A' as i32`); the others are in [`key`].
    Key { key: i32, down: bool, modifiers: i32 },
    /// Text typed while a view has the keyboard.
    Text(String),
    /// The pointer over a view, in points from its top left.
    Pointer { view: usize, x: f32, y: f32 },
    /// A pointer button over a view: 0 primary, 1 secondary, 2 middle.
    Button { view: usize, button: u8, down: bool },
    /// The wheel over a view.
    Scroll { view: usize, dx: f32, dy: f32 },
    /// A session message from this extension on someone else's Studio. Treat it as untrusted.
    Message { from: u8, data: Vec<u8> },
    /// The session changed (joined, left, someone came or went): see [`session_info`].
    Session,
    /// The project changed (`another`: a different project is open now).
    Project { another: bool },
    /// The transport started or stopped. `json`: `{playing, beat, tempo}`.
    Transport { playing: bool, json: String },
    /// The answer to a [`project_tool`] request.
    Reply { request: u32, ok: bool, text: String },
    /// A view was shown or hidden.
    Shown { view: usize, shown: bool },
    /// A view got or lost the keyboard.
    Focus { view: usize, focused: bool },
    /// Draw one of your devices' cards now (the manifest's `card`): `card` is its number in the
    /// events (`CARD_BASE` and up: the pointer over it comes as [`Event::Pointer`] and the rest
    /// under it); `json` is `{card, device, id, track, values: {"param": value}, state (base64),
    /// stopped, enabled}`. Studio's own knobs go where you ask ([`Canvas::knob`]).
    Card { card: usize, canvas: Canvas, json: String },
    /// An event of a newer Studio this crate doesn't know.
    Other { kind: i32, a: i32, b: i32, c: i32 },
}

/// Key codes ([`Event::Key`]).
pub mod key {
    pub const SPACE: i32 = 32;
    pub const COMMA: i32 = 44;
    pub const MINUS: i32 = 45;
    pub const PERIOD: i32 = 46;
    pub const EQUALS: i32 = 61;
    pub const LEFT: i32 = 256;
    pub const RIGHT: i32 = 257;
    pub const UP: i32 = 258;
    pub const DOWN: i32 = 259;
    pub const ENTER: i32 = 260;
    pub const ESCAPE: i32 = 261;
    pub const TAB: i32 = 262;
    pub const BACKSPACE: i32 = 263;
    pub const SHIFT: i32 = 264;
    pub const CTRL: i32 = 265;
    pub const ALT: i32 = 266;
    pub const DELETE: i32 = 267;
    pub const HOME: i32 = 268;
    pub const END: i32 = 269;
    pub const PAGE_UP: i32 = 270;
    pub const PAGE_DOWN: i32 = 271;
    /// F12 is `F1 + 11`.
    pub const F1: i32 = 290;
}

/// Modifier bits ([`Event::Key`]'s `modifiers`).
pub mod modifier {
    pub const SHIFT: i32 = 1;
    pub const CTRL: i32 = 2;
    pub const ALT: i32 = 4;
    /// Cmd on a Mac, Ctrl elsewhere.
    pub const COMMAND: i32 = 8;
}

/// Studio's theme colours ([`theme`]): use them and a view looks like Studio in any theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Background = 0,
    Panel = 1,
    Raised = 2,
    Line = 3,
    Text = 4,
    TextDim = 5,
    TextFaint = 6,
    Accent = 7,
    Good = 8,
    Warn = 9,
    Bad = 10,
}

/// One of Studio's colours, as 0xRRGGBBAA.
pub fn theme(color: Color) -> u32 {
    unsafe { sys::theme_color(color as i32) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left = 0,
    Center = 1,
    Right = 2,
}

/// A view being drawn ([`Event::Draw`]). Coordinates are points from its top left; colours are
/// 0xRRGGBBAA.
#[derive(Debug)]
pub struct Canvas {
    pub width: f32,
    pub height: f32,
}

impl Canvas {
    /// A filled rectangle.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, rgba: u32, radius: f32) {
        unsafe { sys::draw_rect(x, y, w, h, rgba, radius, 0.0) }
    }

    /// A rectangle's outline, `stroke` points thick.
    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, rgba: u32, radius: f32, stroke: f32) {
        unsafe { sys::draw_rect(x, y, w, h, rgba, radius, stroke.max(0.1)) }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, rgba: u32, width: f32) {
        unsafe { sys::draw_line(x1, y1, x2, y2, rgba, width) }
    }

    /// Text with its top at `y`; `x` is its left, middle or right by `align`.
    pub fn text(&self, x: f32, y: f32, size: f32, rgba: u32, align: Align, text: &str) {
        unsafe { sys::draw_text(x, y, size, rgba, align as i32, text.as_ptr(), text.len() as i32) }
    }

    /// A picture: `rgba8` is `width * height * 4` bytes, drawn into the rectangle. `smooth`:
    /// blended when scaled (off: sharp pixels).
    pub fn image(&self, x: f32, y: f32, w: f32, h: f32, rgba8: &[u8], width: u32, height: u32, smooth: bool) {
        if rgba8.len() >= (width * height * 4) as usize {
            unsafe { sys::draw_image(x, y, w, h, rgba8.as_ptr(), width as i32, height as i32, i32::from(smooth)) }
        }
    }

    /// Studio's own knob for one of the device's parameters, in a card only ([`Event::Card`]):
    /// it turns, automates and maps to macros as any of Studio's knobs. `label`: its name under it
    /// (empty: the parameter's).
    pub fn knob(&self, x: f32, y: f32, w: f32, h: f32, param: u32, label: &str) {
        unsafe { sys::draw_knob(x, y, w, h, param as i32, label.as_ptr(), label.len() as i32) }
    }
}

/// A device card's number in events is this and up ([`Event::Card`], [`Event::Pointer`] …).
pub const CARD_BASE: usize = 1 << 20;

/// Whether an event's view is a device's card.
pub fn is_card(view: usize) -> bool {
    view >= CARD_BASE
}

/// Sets a parameter of the device whose card this is (needs `audio`): heard at once; with
/// `done`, kept in the project as one undo step (send `done` when a drag ends). Returns the value
/// as Studio took it (clamped to its range).
pub fn device_set(card: usize, param: u32, value: f64, done: bool) -> Result<f64, String> {
    let a = call(&format!("{{\"op\":\"device.set\",\"card\":{card},\"param\":{param},\"value\":{value},\"done\":{done}}}"))?;
    json_field(&a, "value").and_then(|v| v.parse().ok()).ok_or(a)
}

/// Replaces what the device whose card this is keeps besides its parameters (needs `audio`;
/// at most 1 MB): one undo step; the device starts afresh with it ([`Block::state`]).
pub fn device_state(card: usize, state: &[u8]) -> Result<(), String> {
    call(&format!("{{\"op\":\"device.state\",\"card\":{card},\"state\":\"{}\"}}", base64(state))).map(|_| ())
}

/// Bytes as base64, as a device's state travels in JSON.
pub fn base64(bytes: &[u8]) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            out.push(if i <= chunk.len() { B64[((n >> (18 - 6 * i)) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// A line in Studio's log (Settings > Extensions shows an extension's last lines).
pub fn log(text: &str) {
    unsafe { sys::log(text.as_ptr(), text.len() as i32) }
}

/// Milliseconds since the extension started.
pub fn now() -> f64 {
    unsafe { sys::now() }
}

/// A request as JSON (`{"op": "...", ...}`). `Ok`: the answer's JSON; `Err`: why not.
pub fn call(json: &str) -> Result<String, String> {
    let n = unsafe { sys::call(json.as_ptr(), json.len() as i32) }.max(0) as usize;
    let mut buf = vec![0u8; n];
    unsafe { sys::reply(buf.as_mut_ptr(), n as i32) };
    let reply = String::from_utf8_lossy(&buf).into_owned();
    match reply.strip_prefix("{\"ok\":").and_then(|r| r.strip_suffix('}')) {
        Some(ok) => Ok(ok.to_string()),
        None => Err(json_field(&reply, "error").unwrap_or(reply)),
    }
}

/// A string as JSON, quoted and escaped.
pub fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The first `"key":` of some JSON: a string's text, or a number, `true`, `false`, `null` as
/// written. For simple answers; use a JSON library for more.
pub fn json_field(json: &str, key: &str) -> Option<String> {
    let at = json.find(&format!("\"{key}\":"))? + key.len() + 3;
    let rest = json[at..].trim_start();
    if let Some(text) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        None
    } else {
        let end = rest.find([',', '}', ']']).unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }
}

fn index(answer: Result<String, String>, key: &str) -> Result<usize, String> {
    let a = answer?;
    json_field(&a, key).and_then(|v| v.parse().ok()).ok_or_else(|| format!("no {key} in {a}"))
}

/// Adds a command: an item of Studio's Extensions menu. Returns its number
/// ([`Event::Command`]). The same id again renames it.
pub fn add_command(id: &str, title: &str) -> Result<usize, String> {
    index(call(&format!("{{\"op\":\"command.add\",\"id\":{},\"title\":{}}}", json_string(id), json_string(title))), "command")
}

/// Where a view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A window of its own inside Studio.
    Window,
    /// One more of Studio's views, beside Arrange, Mix and Edit, while shown: in the footer's
    /// row of views, stepped through by the Next view and Previous view keys.
    View,
    /// A panel in Studio's bottom area, with a toggle of its own in the footer; its height the
    /// user drags (the manifest's `panels` are panels from the start).
    Panel,
}

/// Adds a view (needs the `ui` permission). It is hidden until [`show_view`]. `keyboard`: it
/// takes the keyboard when clicked (Esc gives it back to Studio).
pub fn add_view(id: &str, title: &str, place: Place, keyboard: bool) -> Result<usize, String> {
    let place = match place {
        Place::View => "view",
        Place::Panel => "panel",
        Place::Window => "window",
    };
    index(call(&format!("{{\"op\":\"view.add\",\"id\":{},\"title\":{},\"place\":\"{place}\",\"keyboard\":{keyboard}}}", json_string(id), json_string(title))), "view")
}

pub fn show_view(view: usize, shown: bool) {
    let _ = call(&format!("{{\"op\":\"view.show\",\"view\":{view},\"shown\":{shown}}}"));
}

/// A short message at the bottom of Studio's window.
pub fn toast(text: &str) {
    let _ = call(&format!("{{\"op\":\"toast\",\"text\":{}}}", json_string(text)));
}

/// The open project as JSON: its name, tempo and tracks with their devices (needs
/// `project.read`). `null` when none is open.
pub fn project_read() -> Result<String, String> {
    call("{\"op\":\"project.read\"}")
}

/// The project tools as JSON: each one's name, description and input schema (needs
/// `project.edit`). They are the tools Studio's assistant edits with.
pub fn project_tools() -> Result<String, String> {
    call("{\"op\":\"project.tools\"}")
}

/// Runs a project tool with its arguments as JSON (needs `project.edit`). Each run is one undo
/// step and reaches everyone in a session. Returns the request's number; the result comes
/// later as [`Event::Reply`].
pub fn project_tool(name: &str, args_json: &str) -> Result<u32, String> {
    index(call(&format!("{{\"op\":\"project.tool\",\"name\":{},\"args\":{args_json}}}", json_string(name))), "request").map(|r| r as u32)
}

/// The session as JSON: `{"joined": bool, "me": number, "people": [{"name", "number"}]}`.
pub fn session_info() -> String {
    call("{\"op\":\"session.info\"}").unwrap_or_default()
}

/// Why a session message didn't go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// Not in a session.
    NoSession,
    /// The manifest doesn't ask for `session`.
    NotAllowed,
    /// More than 16 KB.
    TooBig,
    /// Too much in one second.
    TooMany,
}

/// Bytes to this extension on one person's Studio (`Some(their number)`) or on everyone's
/// (needs `session`). They arrive in the order sent. A Studio without this extension switched
/// on drops them.
pub fn session_send(to: Option<u8>, data: &[u8]) -> Result<(), SendError> {
    match unsafe { sys::session_send(to.map_or(-1, i32::from), data.as_ptr(), data.len() as i32) } {
        0 => Ok(()),
        -1 => Err(SendError::NoSession),
        -2 => Err(SendError::NotAllowed),
        -3 => Err(SendError::TooBig),
        _ => Err(SendError::TooMany),
    }
}

/// A value you stored, as JSON (`null`: nothing). Stored values outlive Studio.
pub fn storage_get(key: &str) -> String {
    call(&format!("{{\"op\":\"storage.get\",\"key\":{}}}", json_string(key))).unwrap_or_else(|_| "null".into())
}

/// Stores a JSON value under a key (`"null"` removes it). At most 1 MB in all.
pub fn storage_set(key: &str, value_json: &str) -> Result<(), String> {
    call(&format!("{{\"op\":\"storage.set\",\"key\":{},\"value\":{value_json}}}", json_string(key))).map(|_| ())
}

/// Asks for [`Event::Frame`] this often (at most 60 a second) even while no view of yours
/// shows; 0 stops it.
pub fn tick(hz: f32) {
    let _ = call(&format!("{{\"op\":\"tick\",\"hz\":{hz}}}"));
}

/// Asks Studio to load the extension afresh once this call returns: its memory starts clean,
/// its stored values stay.
pub fn reload() {
    let _ = call("{\"op\":\"reload\"}");
}

/// The size of a file in your package's `assets/` folder.
pub fn asset_size(name: &str) -> Option<usize> {
    usize::try_from(unsafe { sys::asset_size(name.as_ptr(), name.len() as i32) }).ok()
}

/// Reads from a file of your package's `assets/` folder; returns how many bytes it read.
pub fn asset_read(name: &str, offset: usize, out: &mut [u8]) -> usize {
    usize::try_from(unsafe { sys::asset_read(name.as_ptr(), name.len() as i32, offset as i32, out.as_mut_ptr(), out.len() as i32) }).unwrap_or(0)
}

/// A whole file of your package's `assets/` folder.
pub fn asset(name: &str) -> Option<Vec<u8>> {
    let mut data = vec![0u8; asset_size(name)?];
    let n = asset_read(name, 0, &mut data);
    data.truncate(n);
    Some(data)
}

fn event_data() -> Vec<u8> {
    let n = unsafe { sys::event_data(std::ptr::null_mut(), 0) }.max(0) as usize;
    let mut data = vec![0u8; n];
    if n > 0 {
        unsafe { sys::event_data(data.as_mut_ptr(), n as i32) };
    }
    data
}

fn event_text() -> String {
    String::from_utf8_lossy(&event_data()).into_owned()
}

/// Turns `oro_event`'s numbers into an [`Event`]. [`extension!`] calls it.
#[doc(hidden)]
pub fn decode(kind: i32, a: i32, b: i32, c: i32) -> Event {
    let view = a.max(0) as usize;
    match kind {
        1 => Event::Frame { ms: a.max(0) as u32 },
        2 => Event::Draw { view, canvas: Canvas { width: b as f32, height: c as f32 } },
        3 => Event::Command(view),
        4 => Event::Key { key: a, down: b != 0, modifiers: c },
        5 => Event::Text(event_text()),
        6 => Event::Pointer { view, x: b as f32, y: c as f32 },
        7 => Event::Button { view, button: b as u8, down: c != 0 },
        8 => Event::Scroll { view, dx: b as f32, dy: c as f32 },
        9 => Event::Message { from: a as u8, data: event_data() },
        10 => Event::Session,
        11 => Event::Project { another: a != 0 },
        12 => Event::Transport { playing: a != 0, json: event_text() },
        13 => Event::Reply { request: a as u32, ok: b != 0, text: event_text() },
        14 => Event::Shown { view, shown: b != 0 },
        15 => Event::Focus { view, focused: b != 0 },
        16 => Event::Card { card: view, canvas: Canvas { width: b as f32, height: c as f32 }, json: event_text() },
        _ => Event::Other { kind, a, b, c },
    }
}

// ------------------------------------------------------------------------------------------ devices

/// What a device hears and sends besides its sound ([`Block::events`], [`Block::send`]).
pub mod note {
    /// A note struck: `value` its velocity, 0..1.
    pub const ON: u8 = 1;
    /// A note let go.
    pub const OFF: u8 = 2;
    /// A note's own tuning, `value` in semitones.
    pub const TUNING: u8 = 3;
    /// A note's own pressure, 0..1.
    pub const PRESSURE: u8 = 4;
    /// The channel's pitch bend, -1..1.
    pub const BEND: u8 = 5;
    /// The channel's pressure, 0..1.
    pub const CHANNEL_PRESSURE: u8 = 6;
    /// A controller: `key` is its number, `value` 0..1.
    pub const CONTROLLER: u8 = 7;
    /// Every note let go (the transport stopped).
    pub const ALL_OFF: u8 = 8;
    /// The most a block brings, and a note effect sends in one.
    pub const MAX: usize = 1024;
}

/// A note or a controller, at its frame in the block ([`note`]'s kinds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEvent {
    pub frame: u32,
    pub kind: u8,
    pub channel: u8,
    /// A note's key; a controller's number.
    pub key: u8,
    pub value: f32,
}

/// A block of a device's work (or part of one: a block is cut where its parameters change and
/// its notes come). An effect's sound comes in `left` and `right` and goes out as you leave
/// it; an instrument's come in silent and what you leave there is added to the track's; a note
/// effect's are empty (its sound passes it by) and it [`send`](Block::send)s its notes.
pub struct Block<'a> {
    pub frames: usize,
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
    /// What came in for it, in time order.
    pub events: &'a [NoteEvent],
}

impl Block<'_> {
    /// A note effect's note (or controller) out, at its frame. False when there's no room, or
    /// this isn't a note effect.
    pub fn send(&self, e: NoteEvent) -> bool {
        unsafe { sys::event_out(e.frame as i32, i32::from(e.kind), i32::from(e.channel), i32::from(e.key), e.value) == 0 }
    }

    /// The song's tempo (beats a minute).
    pub fn tempo(&self) -> f64 {
        unsafe { sys::tempo() }
    }

    /// Where the song is at the block's first frame, in beats.
    pub fn beat(&self) -> f64 {
        unsafe { sys::beat() }
    }

    /// The transport plays.
    pub fn playing(&self) -> bool {
        unsafe { sys::playing() != 0 }
    }

    /// A parameter's value now.
    pub fn param(&self, id: u32) -> f64 {
        unsafe { sys::param(id as i32) }
    }
}

/// What the device keeps besides its parameters, as the project has it (its card sets it:
/// [`device_state`]). Read it in [`Device::new`].
pub fn state() -> Vec<u8> {
    let n = unsafe { sys::device_state(std::ptr::null_mut(), 0) }.max(0) as usize;
    let mut out = vec![0u8; n];
    if n > 0 {
        unsafe { sys::device_state(out.as_mut_ptr(), n as i32) };
    }
    out
}

/// A device of your extension's (the manifest's `devices`). Studio makes one for each device in
/// a project, each in an instance of the module of its own, and runs it on its audio thread: do
/// everything that allocates in [`new`](Device::new). It hears the project only: its parameters,
/// its state, its notes, the transport. So it sounds the same on every Studio in a session.
pub trait Device: 'static {
    /// Makes device number `device` (its place in the manifest's `devices`). Its parameters come
    /// next, each through [`param`](Device::param).
    fn new(device: usize, sample_rate: f64, max_frames: usize) -> Self;
    /// A parameter's new value (plain, in its unit), between blocks.
    fn param(&mut self, _id: u32, _value: f64) {}
    /// A block.
    fn process(&mut self, block: &mut Block);
    /// Back to silence (its parameters kept).
    fn reset(&mut self) {}
    /// Frames its sound comes out late.
    fn latency(&self) -> u32 {
        0
    }
    /// Silence in gives silence out now: Studio may let it sleep. (Never, unless you say so.)
    fn at_rest(&self) -> bool {
        false
    }
}

/// What [`device!`] keeps: the device and its buffers, made before it plays.
#[doc(hidden)]
pub struct DeviceHost<D> {
    pub device: D,
    left: Vec<f32>,
    right: Vec<f32>,
    events: Vec<NoteEvent>,
    raw: Vec<u8>,
}

impl<D: Device> DeviceHost<D> {
    pub fn new(device: usize, sample_rate: f64, max_frames: usize) -> Self {
        let max_frames = max_frames.max(1);
        DeviceHost {
            device: D::new(device, sample_rate, max_frames),
            left: vec![0.0; max_frames],
            right: vec![0.0; max_frames],
            events: Vec::with_capacity(note::MAX),
            raw: vec![0u8; note::MAX * 12],
        }
    }

    pub fn process(&mut self, frames: usize) {
        let n = frames.min(self.left.len());
        let (l, r) = (&mut self.left[..n], &mut self.right[..n]);
        l.fill(0.0);
        r.fill(0.0);
        unsafe {
            sys::audio_in(0, l.as_mut_ptr(), n as i32);
            sys::audio_in(1, r.as_mut_ptr(), n as i32);
        }
        let count = (unsafe { sys::events_in(self.raw.as_mut_ptr(), note::MAX as i32) }.max(0) as usize).min(note::MAX);
        self.events.clear();
        for e in self.raw[..count * 12].chunks_exact(12) {
            self.events.push(NoteEvent {
                frame: u32::from_le_bytes([e[0], e[1], e[2], e[3]]),
                kind: e[4],
                channel: e[5],
                key: e[6],
                value: f32::from_le_bytes([e[8], e[9], e[10], e[11]]),
            });
        }
        let mut block = Block { frames: n, left: l, right: r, events: &self.events };
        self.device.process(&mut block);
        unsafe {
            sys::audio_out(0, self.left.as_ptr(), n as i32);
            sys::audio_out(1, self.right.as_ptr(), n as i32);
        }
    }
}

/// Makes a type the module's devices: exports `oro_device_init`, `oro_device_process` and the
/// rest. With [`extension!`] beside it, the same module has commands and views (and draws the
/// devices' cards); without it, it is only devices.
#[macro_export]
macro_rules! device {
    ($ty:ty) => {
        static mut ORO_DEVICE: Option<$crate::DeviceHost<$ty>> = None;

        fn oro_device() -> Option<&'static mut $crate::DeviceHost<$ty>> {
            // (Studio calls a device's instance on one thread, one call at a time)
            unsafe { (*core::ptr::addr_of_mut!(ORO_DEVICE)).as_mut() }
        }

        #[no_mangle]
        pub extern "C" fn oro_device_init(device: i32, sample_rate: f64, max_frames: i32) -> i32 {
            let host = $crate::DeviceHost::<$ty>::new(device.max(0) as usize, sample_rate, max_frames.max(1) as usize);
            unsafe { *core::ptr::addr_of_mut!(ORO_DEVICE) = Some(host) };
            0
        }

        #[no_mangle]
        pub extern "C" fn oro_device_param(id: i32, value: f64) {
            if let Some(d) = oro_device() {
                $crate::Device::param(&mut d.device, id as u32, value);
            }
        }

        #[no_mangle]
        pub extern "C" fn oro_device_process(frames: i32) {
            if let Some(d) = oro_device() {
                d.process(frames.max(0) as usize);
            }
        }

        #[no_mangle]
        pub extern "C" fn oro_device_reset() {
            if let Some(d) = oro_device() {
                $crate::Device::reset(&mut d.device);
            }
        }

        #[no_mangle]
        pub extern "C" fn oro_device_latency() -> i32 {
            oro_device().map_or(0, |d| $crate::Device::latency(&d.device) as i32)
        }

        #[no_mangle]
        pub extern "C" fn oro_device_rest() -> i32 {
            oro_device().map_or(0, |d| i32::from($crate::Device::at_rest(&d.device)))
        }
    };
}

/// Makes a type the module's extension: exports `oro_init` and `oro_event`.
#[macro_export]
macro_rules! extension {
    ($ty:ty) => {
        static mut ORO_EXTENSION: Option<$ty> = None;

        #[no_mangle]
        pub extern "C" fn oro_init() {
            let ext = <$ty as $crate::Extension>::init();
            // (Studio calls the module on one thread, one call at a time)
            unsafe { *core::ptr::addr_of_mut!(ORO_EXTENSION) = Some(ext) };
        }

        #[no_mangle]
        pub extern "C" fn oro_event(kind: i32, a: i32, b: i32, c: i32) {
            if let Some(ext) = unsafe { (*core::ptr::addr_of_mut!(ORO_EXTENSION)).as_mut() } {
                $crate::Extension::event(ext, $crate::decode(kind, a, b, c));
            }
        }
    };
}
