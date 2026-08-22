//! Panelbench adapter: the sunrise clock in the browser.
//!
//! The whole point of emulator-first here: the Clock slider scrubs the dawn
//! ramp, so the light design can be tuned without setting a 6am alarm.

#![cfg_attr(target_arch = "wasm32", no_std)]

use panelbench::{EmulatorApp, Frame};
use sunrise_core::{update, Event, State, MINUTES_PER_DAY};

const MANIFEST: &str = r#"{
  "app": "sunrise-clock",
  "abi": 1,
  "surfaces": [
    { "name": "panel", "width": 64, "height": 32, "look": "led-matrix" }
  ],
  "controls": [
    { "id": 0, "kind": "toggle", "label": "Sweep the day", "default": 1 },
    { "id": 1, "kind": "slider", "label": "Clock", "min": 0, "max": 1439, "default": 390 },
    { "id": 2, "kind": "slider", "label": "Wake", "min": 300, "max": 600, "default": 420 },
    { "id": 3, "kind": "slider", "label": "Bed", "min": 1020, "max": 1320, "default": 1170 }
  ]
}"#;

pub struct App {
    state: State,
    /// When set, the clock sweeps the whole day off `millis` (a full day in
    /// ~72 s). Scrubbing the Clock slider drops back to manual.
    sweep: bool,
}

impl EmulatorApp for App {
    fn create() -> Self {
        App { state: State::new(), sweep: true }
    }

    fn manifest() -> &'static str {
        MANIFEST
    }

    fn control(&mut self, id: u32, value: u32) {
        match id {
            0 => self.sweep = value != 0,
            1 => {
                self.sweep = false;
                update(&mut self.state, Event::SetClock(value as u16));
            }
            2 => update(&mut self.state, Event::SetWake(value as u16)),
            3 => update(&mut self.state, Event::SetBed(value as u16)),
            _ => {}
        }
    }

    fn render(&mut self, surface: u32, millis: u64, frame: &mut Frame<'_>) {
        if surface != 0 {
            return;
        }
        if self.sweep {
            update(
                &mut self.state,
                Event::SetClock(((millis / 50) % MINUTES_PER_DAY as u64) as u16),
            );
        }
        let _ = sunrise_render::render(&self.state, millis, frame);
    }
}

panelbench::export_app!(App, surfaces = [(64, 32)]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_paints_and_controls_apply() {
        let mut app = App::create();
        app.control(0, 0); // manual
        app.control(1, 405); // mid-dawn
        let mut buf = vec![0u8; 64 * 32 * 4];
        let mut frame = Frame::new(&mut buf, 64, 32);
        app.render(0, 2000, &mut frame);
        assert!(buf.chunks_exact(4).all(|px| px[3] == 0xFF));
        assert_eq!(app.state.clock_min, 405);
        assert!(!app.sweep);
    }
}
