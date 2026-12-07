//! Tremolo: the SDK's example of a device, an audio effect with a card of its own.
//!
//! - **The device** (`Tremolo`, [`device!`]): the sound's level swings, `Rate` times a second
//!   (or once a beat with `Sync`, following the song), `Depth` deep, as a sine or a square. It
//!   runs on Studio's audio thread: everything it needs is made in `new`, nothing in `process`.
//! - **Its card** (`TremoloCard`, [`extension!`]): the swing drawn over two cycles, Studio's own
//!   knobs for Rate and Depth (they automate and map to macros as any), and two buttons of its
//!   own for the shape and sync, set with `device_set`.

use oroboro_studio_ext::*;

// ------------------------------------------------------------------------------------------ the device

const RATE: u32 = 0;
const DEPTH: u32 = 1;
const SHAPE: u32 = 2;
const SYNC: u32 = 3;

struct Tremolo {
    sample_rate: f64,
    phase: f64,
    rate: f64,
    depth: f32,
    square: bool,
    sync: bool,
    /// The level as it was last (a square's edges are smoothed over a few milliseconds).
    level: f32,
    smooth: f32,
}

/// The swing at a phase (cycles): 0 (all the way down) to 1.
fn swing(phase: f64, square: bool) -> f32 {
    let s = (phase * std::f64::consts::TAU).sin() as f32;
    let s = if square { s.signum() } else { s };
    0.5 + 0.5 * s
}

impl Device for Tremolo {
    fn new(_device: usize, sample_rate: f64, _max_frames: usize) -> Self {
        Tremolo {
            sample_rate,
            phase: 0.0,
            rate: 4.0,
            depth: 0.5,
            square: false,
            sync: false,
            level: 1.0,
            smooth: (1.0 - (-1.0 / (0.003 * sample_rate)).exp()) as f32,
        }
    }

    fn param(&mut self, id: u32, value: f64) {
        match id {
            RATE => self.rate = value,
            DEPTH => self.depth = (value / 100.0) as f32,
            SHAPE => self.square = value >= 0.5,
            SYNC => self.sync = value >= 0.5,
            _ => {}
        }
    }

    fn process(&mut self, block: &mut Block) {
        // synced: a cycle a beat, from where the song is (the same on every Studio)
        let step = if self.sync { block.tempo() / 60.0 / self.sample_rate } else { self.rate / self.sample_rate };
        if self.sync {
            self.phase = block.beat().rem_euclid(1.0);
        }
        for i in 0..block.frames {
            let target = 1.0 - self.depth * (1.0 - swing(self.phase, self.square));
            self.level += (target - self.level) * self.smooth;
            block.left[i] *= self.level;
            block.right[i] *= self.level;
            self.phase = (self.phase + step).fract();
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.level = 1.0;
    }
}

device!(Tremolo);

// ------------------------------------------------------------------------------------------ its card

/// The card's side runs in the extension's own instance on Studio's UI thread: it hears the
/// card's events and draws it; it doesn't play.
struct TremoloCard {
    pointer: (f32, f32),
    /// Its buttons as last drawn: x, y, width, height.
    shape_button: [f32; 4],
    sync_button: [f32; 4],
    /// The values as the card last showed them (the card's JSON).
    values: [f64; 4],
}

fn inside(r: &[f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

/// A parameter's value in the card's JSON (`"values":{"0":4.0,...}`).
fn value_of(json: &str, id: u32) -> Option<f64> {
    let values = &json[json.find("\"values\":")?..];
    let values = &values[..values.find('}')? + 1];
    json_field(values, &id.to_string())?.parse().ok()
}

impl TremoloCard {
    fn button(&self, canvas: &Canvas, r: [f32; 4], label: &str, on: bool) {
        canvas.rect(r[0], r[1], r[2], r[3], if on { theme(Color::Accent) } else { theme(Color::Raised) }, 5.0);
        if inside(&r, self.pointer) {
            canvas.outline(r[0], r[1], r[2], r[3], theme(Color::Text), 5.0, 1.0);
        }
        let text = if on { theme(Color::Background) } else { theme(Color::Text) };
        canvas.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 6.0, 11.0, text, Align::Center, label);
    }

    fn draw(&mut self, canvas: &Canvas, json: &str) {
        for id in [RATE, DEPTH, SHAPE, SYNC] {
            if let Some(v) = value_of(json, id) {
                self.values[id as usize] = v;
            }
        }
        let (w, h) = (canvas.width, canvas.height);
        canvas.rect(0.0, 0.0, w, h, theme(Color::Panel), 6.0);
        let stopped = json_field(json, "stopped").filter(|s| s != "null");
        // the swing, over two cycles: the level from full (top) down by the depth
        let graph = [10.0, 10.0, w - 20.0, (h - 70.0).max(30.0)];
        canvas.rect(graph[0], graph[1], graph[2], graph[3], theme(Color::Background), 4.0);
        let depth = (self.values[DEPTH as usize] / 100.0) as f32;
        let square = self.values[SHAPE as usize] >= 0.5;
        let y_of = |level: f32| graph[1] + 4.0 + (1.0 - level) * (graph[3] - 8.0);
        let steps = 96;
        let mut last = None;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let level = 1.0 - depth * (1.0 - swing(t * 2.0, square));
            let p = (graph[0] + t as f32 * graph[2], y_of(level));
            if let Some((x, y)) = last {
                canvas.line(x, y, p.0, p.1, theme(Color::Accent), 2.0);
            }
            last = Some(p);
        }
        canvas.line(graph[0], y_of(1.0), graph[0] + graph[2], y_of(1.0), theme(Color::Line), 1.0);
        let rate = if self.values[SYNC as usize] >= 0.5 {
            "a cycle a beat".to_string()
        } else {
            format!("{:.2} Hz", self.values[RATE as usize])
        };
        canvas.text(graph[0] + 6.0, graph[1] + 4.0, 11.0, theme(Color::TextDim), Align::Left, &rate);
        if let Some(why) = stopped {
            canvas.text(graph[0] + 6.0, graph[1] + 20.0, 11.0, theme(Color::Bad), Align::Left, &why);
        }
        // Studio's knobs for Rate and Depth; its own buttons for the shape and sync
        let row = h - 52.0;
        canvas.knob(10.0, row, 92.0, 42.0, RATE, "RATE");
        canvas.knob(106.0, row, 92.0, 42.0, DEPTH, "DEPTH");
        self.shape_button = [w - 92.0, row + 2.0, 82.0, 18.0];
        self.sync_button = [w - 92.0, row + 23.0, 82.0, 18.0];
        self.button(canvas, self.shape_button, if square { "SQUARE" } else { "SINE" }, false);
        self.button(canvas, self.sync_button, "SYNC", self.values[SYNC as usize] >= 0.5);
    }
}

impl Extension for TremoloCard {
    fn init() -> Self {
        TremoloCard { pointer: (-1.0, -1.0), shape_button: [0.0; 4], sync_button: [0.0; 4], values: [4.0, 50.0, 0.0, 0.0] }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Card { canvas, json, .. } => self.draw(&canvas, &json),
            Event::Pointer { view, x, y } if is_card(view) => self.pointer = (x, y),
            Event::Button { view, button: 0, down: true } if is_card(view) => {
                if inside(&self.shape_button, self.pointer) {
                    let to = if self.values[SHAPE as usize] >= 0.5 { 0.0 } else { 1.0 };
                    let _ = device_set(view, SHAPE, to, true);
                }
                if inside(&self.sync_button, self.pointer) {
                    let to = if self.values[SYNC as usize] >= 0.5 { 0.0 } else { 1.0 };
                    let _ = device_set(view, SYNC, to, true);
                }
            }
            _ => {}
        }
    }
}

extension!(TremoloCard);
