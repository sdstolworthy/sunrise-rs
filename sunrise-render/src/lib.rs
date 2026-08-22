//! Display-agnostic rendering for the sunrise clock. Draws against
//! `embedded_graphics::DrawTarget<Color = Rgb888>` so the same scene renders
//! to the HUB75 panel, the browser emulator, and host tests. `no_std`,
//! zero alloc, no clock — time arrives as state + an animation counter.

#![no_std]

use core::fmt::Write as _;

use embedded_graphics::mono_font::ascii::FONT_6X10;
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics::text::Text;
use sunrise_core::{PhaseKind, State, DAWN_RAMP_MIN};

pub const WIDTH: u32 = 64;
pub const HEIGHT: u32 = 32;

const HORIZON: i32 = 26;

fn lerp(a: u8, b: u8, t: u32) -> u8 {
    let t = t.min(255) as i32;
    (a as i32 + (b as i32 - a as i32) * t / 255) as u8
}

fn mix(a: Rgb888, b: Rgb888, t: u32) -> Rgb888 {
    Rgb888::new(lerp(a.r(), b.r(), t), lerp(a.g(), b.g(), t), lerp(a.b(), b.b(), t))
}

/// Sparse deterministic starfield with a slow twinkle.
fn star_at(x: i32, y: i32, anim_millis: u64) -> bool {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let h = n % 149;
    if h > 3 {
        return false;
    }
    // each star twinkles on its own beat
    ((anim_millis / 400) as u32 + h * 7) % 5 != 0
}

/// Render one full frame. Paints every pixel.
pub fn render<D: DrawTarget<Color = Rgb888>>(
    state: &State,
    anim_millis: u64,
    target: &mut D,
) -> Result<(), D::Error> {
    let phase = state.phase();
    let t = phase.progress as u32;

    // sky endpoints per phase: (zenith, horizon), sun altitude 0..=255
    let (zenith, horizon_c, sun_alt, sun_color) = match phase.kind {
        PhaseKind::Night => (
            Rgb888::new(2, 2, 8),
            Rgb888::new(6, 4, 18),
            0,
            Rgb888::BLACK,
        ),
        PhaseKind::Dawn => (
            mix(Rgb888::new(4, 3, 16), Rgb888::new(60, 70, 120), t),
            mix(Rgb888::new(40, 8, 20), Rgb888::new(255, 120, 40), t),
            (t * 140 / 255) as u32,
            mix(Rgb888::new(180, 40, 10), Rgb888::new(255, 180, 60), t),
        ),
        PhaseKind::Wake => (
            Rgb888::new(70, 110, 160),
            Rgb888::new(255, 190, 110),
            150,
            Rgb888::new(255, 210, 80),
        ),
        PhaseKind::Day => (
            Rgb888::new(70, 130, 190),
            Rgb888::new(160, 200, 230),
            220,
            Rgb888::new(255, 230, 120),
        ),
        PhaseKind::Dusk => (
            mix(Rgb888::new(60, 90, 150), Rgb888::new(20, 8, 40), t),
            mix(Rgb888::new(200, 120, 80), Rgb888::new(60, 16, 40), t),
            (140u32).saturating_sub(t * 140 / 255),
            mix(Rgb888::new(255, 160, 60), Rgb888::new(120, 30, 20), t),
        ),
    };

    let night = matches!(phase.kind, PhaseKind::Night);
    let sun_y = HORIZON - (sun_alt as i32 * (HORIZON - 7) / 255);
    let (sun_x, sun_r2) = (32i32, 18i32);

    for y in 0..HEIGHT as i32 {
        for x in 0..WIDTH as i32 {
            let mut c = if y >= HORIZON {
                // ground band
                let g = if night { 3 } else { 14 + (sun_alt / 10) as u8 };
                Rgb888::new(g / 2, g, g / 3)
            } else {
                let mut sky = mix(zenith, horizon_c, (y as u32 * 255) / HORIZON as u32);
                if night && star_at(x, y, anim_millis) {
                    sky = Rgb888::new(140, 140, 160);
                }
                sky
            };

            if !night && y < HORIZON {
                let d2 = (x - sun_x) * (x - sun_x) + (y - sun_y) * (y - sun_y) * 2;
                if d2 <= sun_r2 {
                    c = sun_color;
                } else if d2 <= sun_r2 * 4 {
                    c = mix(c, sun_color, 96);
                }
            }
            target.draw_iter([Pixel(Point::new(x, y), c)].into_iter())?;
        }
    }

    // green "OK to wake" bar, gently pulsing
    if phase.kind == PhaseKind::Wake {
        let pulse = 160 + ((anim_millis / 80) % 60) as u8;
        let green = Rgb888::new(20, pulse, 40);
        for x in 0..WIDTH as i32 {
            for y in (HEIGHT as i32 - 3)..HEIGHT as i32 {
                target.draw_iter([Pixel(Point::new(x, y), green)].into_iter())?;
            }
        }
    }

    // clock, dim red at night so it doesn't light the room
    let ink = match phase.kind {
        PhaseKind::Night => Rgb888::new(90, 10, 10),
        PhaseKind::Dawn | PhaseKind::Dusk => Rgb888::new(255, 220, 180),
        PhaseKind::Wake | PhaseKind::Day => Rgb888::WHITE,
    };
    let mut buf = FixedBuf::default();
    let _ = write!(buf, "{}:{:02}", state.clock_min / 60, state.clock_min % 60);
    let x = (WIDTH as i32 - buf.as_str().len() as i32 * 6) / 2;
    Text::new(buf.as_str(), Point::new(x, 9), MonoTextStyle::new(&FONT_6X10, ink))
        .draw(target)?;

    // countdown dots during the dawn ramp: one dot per 5 minutes remaining
    if phase.kind == PhaseKind::Dawn {
        let remaining = state.wake_min.saturating_sub(state.clock_min);
        let dots = (remaining as i32 + 4) / 5;
        for d in 0..dots.min((DAWN_RAMP_MIN as i32 + 4) / 5) {
            target.draw_iter(
                [Pixel(Point::new(3 + d * 4, HEIGHT as i32 - 2), Rgb888::new(255, 150, 60))]
                    .into_iter(),
            )?;
        }
    }

    Ok(())
}

/// Fixed-capacity text buffer so the no_std render path can format without alloc.
#[derive(Default)]
struct FixedBuf {
    bytes: [u8; 8],
    len: usize,
}

impl FixedBuf {
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl core::fmt::Write for FixedBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &b in s.as_bytes() {
            if self.len < self.bytes.len() {
                self.bytes[self.len] = b;
                self.len += 1;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use panelbench::Frame;
    use std::vec;
    use sunrise_core::Event;

    fn paint(state: &State) -> std::vec::Vec<u8> {
        let mut buf = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        let mut frame = Frame::new(&mut buf, WIDTH, HEIGHT);
        render(state, 1234, &mut frame).unwrap();
        buf
    }

    #[test]
    fn every_phase_paints_every_pixel() {
        let mut s = State::new();
        for clock in [120u16, 405, 430, 720, 1155, 1300] {
            sunrise_core::update(&mut s, Event::SetClock(clock));
            let buf = paint(&s);
            assert!(
                buf.chunks_exact(4).all(|px| px[3] == 0xFF),
                "clock {clock} left unpainted pixels"
            );
        }
    }

    #[test]
    fn night_is_dark_and_wake_is_bright() {
        // sum RGB only — alpha is a constant 0xFF everywhere and would drown the signal
        let rgb_sum = |buf: &[u8]| -> u32 {
            buf.chunks_exact(4).map(|px| px[0] as u32 + px[1] as u32 + px[2] as u32).sum()
        };
        let mut s = State::new();
        sunrise_core::update(&mut s, Event::SetClock(120));
        let night = rgb_sum(&paint(&s));
        sunrise_core::update(&mut s, Event::SetClock(430));
        let wake = rgb_sum(&paint(&s));
        assert!(wake > night * 3, "wake {wake} should far outshine night {night}");
    }
}
