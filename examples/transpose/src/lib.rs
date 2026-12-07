//! Transpose: the SDK's example of a note effect.
//!
//! Every note it hears comes out `Semitones` higher (or lower), and `Octaves` octaves further;
//! each held note remembers the key it went out on, so it's let go where it sounds even after a
//! knob moved. Controllers, bends and the channel's pressure pass as they came. It has no card of
//! its own (Studio shows its knobs), and no commands or views: the module is only its device
//! ([`device!`] without [`extension!`]).
//!
//! It runs on Studio's audio thread, a block at a time: what it needs is made in `new`.

use oroboro_studio_ext::*;

const SEMITONES: u32 = 0;
const OCTAVES: u32 = 1;

struct Transpose {
    semitones: i32,
    octaves: i32,
    /// The key each held note went out on, by channel and key (-1: none).
    sounding: [[i16; 128]; 16],
}

impl Device for Transpose {
    fn new(_device: usize, _sample_rate: f64, _max_frames: usize) -> Self {
        Transpose { semitones: 0, octaves: 0, sounding: [[-1; 128]; 16] }
    }

    fn param(&mut self, id: u32, value: f64) {
        match id {
            SEMITONES => self.semitones = value.round() as i32,
            OCTAVES => self.octaves = value.round() as i32,
            _ => {}
        }
    }

    fn process(&mut self, block: &mut Block) {
        let by = self.semitones + 12 * self.octaves;
        for e in block.events {
            let (c, k) = (usize::from(e.channel & 15), usize::from(e.key & 127));
            let out = match e.kind {
                note::ON => {
                    let to = k as i32 + by;
                    if !(0..=127).contains(&to) {
                        continue; // past the keyboard: no note
                    }
                    self.sounding[c][k] = to as i16;
                    to
                }
                note::OFF | note::TUNING | note::PRESSURE => {
                    let to = self.sounding[c][k];
                    if to < 0 {
                        continue;
                    }
                    if e.kind == note::OFF {
                        self.sounding[c][k] = -1;
                    }
                    i32::from(to)
                }
                note::ALL_OFF => {
                    self.reset();
                    k as i32
                }
                // a controller, a bend, the channel's pressure: as it came
                _ => k as i32,
            };
            block.send(NoteEvent { key: out as u8, ..*e });
        }
    }

    fn reset(&mut self) {
        self.sounding = [[-1; 128]; 16];
    }
}

device!(Transpose);
