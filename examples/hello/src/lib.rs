//! Hello: the SDK's example extension.
//!
//! - a command in its own menu under Extensions that opens a window;
//! - the window: a counter you click (kept between runs), the open project's track count, and
//!   a Wave button that sends a message to this extension on the other Studios of a session.

use oroboro_studio_ext::*;

struct Hello {
    command: usize,
    view: usize,
    shown: bool,
    count: u32,
    tracks: Option<usize>,
    pointer: (f32, f32),
    /// The buttons as last drawn: x, y, width, height.
    count_button: [f32; 4],
    wave_button: [f32; 4],
    said: String,
}

fn inside(r: &[f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

impl Hello {
    /// The project's tracks, counted in its JSON (each track has one "depth").
    fn count_tracks(&mut self) {
        self.tracks = project_read().ok().filter(|p| p != "null").map(|p| p.matches("\"depth\":").count());
    }

    fn button(&self, canvas: &Canvas, r: [f32; 4], label: &str) {
        canvas.rect(r[0], r[1], r[2], r[3], theme(Color::Raised), 6.0);
        if inside(&r, self.pointer) {
            canvas.outline(r[0], r[1], r[2], r[3], theme(Color::Accent), 6.0, 1.0);
        }
        canvas.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 7.0, 13.0, theme(Color::Text), Align::Center, label);
    }

    fn draw(&mut self, canvas: &Canvas) {
        canvas.rect(0.0, 0.0, canvas.width, canvas.height, theme(Color::Panel), 0.0);
        canvas.text(16.0, 14.0, 18.0, theme(Color::Text), Align::Left, "Hello from an extension");
        let tracks = match self.tracks {
            Some(n) => format!("The open project has {n} tracks."),
            None => "No project is open.".to_string(),
        };
        canvas.text(16.0, 44.0, 13.0, theme(Color::TextDim), Align::Left, &tracks);
        self.count_button = [16.0, 76.0, 150.0, 30.0];
        self.wave_button = [176.0, 76.0, 150.0, 30.0];
        self.button(canvas, self.count_button, &format!("Clicked {} times", self.count));
        self.button(canvas, self.wave_button, "Wave to the session");
        canvas.text(16.0, 120.0, 12.0, theme(Color::TextFaint), Align::Left, &self.said);
    }

    fn click(&mut self) {
        if inside(&self.count_button, self.pointer) {
            self.count += 1;
            let _ = storage_set("count", &self.count.to_string());
        } else if inside(&self.wave_button, self.pointer) {
            self.said = match session_send(None, b"wave") {
                Ok(()) => "Waved.".to_string(),
                Err(SendError::NoSession) => "You're not in a session.".to_string(),
                Err(e) => format!("Couldn't wave: {e:?}"),
            };
        }
    }
}

impl Extension for Hello {
    fn init() -> Self {
        let mut hello = Hello {
            command: add_command("open", "Open the window").unwrap_or(0),
            view: add_view("main", "Hello", Place::Window, false).unwrap_or(0),
            shown: false,
            count: storage_get("count").parse().unwrap_or(0),
            tracks: None,
            pointer: (-1.0, -1.0),
            count_button: [0.0; 4],
            wave_button: [0.0; 4],
            said: String::new(),
        };
        hello.count_tracks();
        hello
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Command(c) if c == self.command => {
                self.shown = !self.shown;
                show_view(self.view, self.shown);
            }
            Event::Shown { shown, .. } => self.shown = shown,
            Event::Draw { canvas, .. } => self.draw(&canvas),
            Event::Pointer { x, y, .. } => self.pointer = (x, y),
            Event::Button { button: 0, down: false, .. } => self.click(),
            Event::Project { .. } => self.count_tracks(),
            Event::Message { from, data } if data == b"wave" => {
                // (a message is untrusted: this one only ever makes a toast)
                toast(&format!("Person {from} waves"));
            }
            _ => {}
        }
    }
}

extension!(Hello);
