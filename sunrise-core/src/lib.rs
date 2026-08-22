//! Pure state for the sunrise clock: minute-of-day in, light phase out.
//! No I/O, no clock — shells (firmware, emulator) inject time via events.

#![no_std]

/// Minutes the dawn ramp runs before wake time.
pub const DAWN_RAMP_MIN: u16 = 30;
/// Minutes the green "OK to wake" window holds after wake time.
pub const WAKE_HOLD_MIN: u16 = 60;
/// Minutes the dusk ramp runs before bedtime.
pub const DUSK_RAMP_MIN: u16 = 30;

pub const MINUTES_PER_DAY: u16 = 1440;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State {
    /// Current wall-clock time, minutes after midnight.
    pub clock_min: u16,
    /// Wake ("OK to wake") time, minutes after midnight.
    pub wake_min: u16,
    /// Bedtime, minutes after midnight.
    pub bed_min: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    SetClock(u16),
    SetWake(u16),
    SetBed(u16),
}

pub fn update(state: &mut State, event: Event) {
    match event {
        Event::SetClock(m) => state.clock_min = m % MINUTES_PER_DAY,
        Event::SetWake(m) => state.wake_min = m % MINUTES_PER_DAY,
        Event::SetBed(m) => state.bed_min = m % MINUTES_PER_DAY,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhaseKind {
    /// Lights out: dim red clock, stars.
    Night,
    /// The ramp: horizon glow grows, sun climbs.
    Dawn,
    /// Green light — OK to get up.
    Wake,
    /// Plain daytime.
    Day,
    /// Wind-down ramp before bed.
    Dusk,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Phase {
    pub kind: PhaseKind,
    /// 0..=255 through Dawn/Wake/Dusk; 0 for Night/Day.
    pub progress: u8,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// 6:30 current, 7:00 wake, 19:30 bed.
    pub const fn new() -> Self {
        State { clock_min: 390, wake_min: 420, bed_min: 1170 }
    }

    /// Derive the light phase. Assumes a same-day ordering
    /// (dawn ramp start < wake < bed, all within one day), which `update`'s
    /// callers keep by construction — the manifest sliders are range-limited.
    pub fn phase(&self) -> Phase {
        let c = self.clock_min % MINUTES_PER_DAY;
        let dawn_start = self.wake_min.saturating_sub(DAWN_RAMP_MIN);
        let wake_end = self.wake_min + WAKE_HOLD_MIN;
        let dusk_start = self.bed_min.saturating_sub(DUSK_RAMP_MIN);

        let ramp = |from: u16, len: u16| -> u8 {
            (((c - from) as u32 * 255) / len.max(1) as u32).min(255) as u8
        };

        if c >= dawn_start && c < self.wake_min {
            Phase { kind: PhaseKind::Dawn, progress: ramp(dawn_start, DAWN_RAMP_MIN) }
        } else if c >= self.wake_min && c < wake_end {
            Phase { kind: PhaseKind::Wake, progress: ramp(self.wake_min, WAKE_HOLD_MIN) }
        } else if c >= wake_end && c < dusk_start {
            Phase { kind: PhaseKind::Day, progress: 0 }
        } else if c >= dusk_start && c < self.bed_min {
            Phase { kind: PhaseKind::Dusk, progress: ramp(dusk_start, DUSK_RAMP_MIN) }
        } else {
            Phase { kind: PhaseKind::Night, progress: 0 }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_over_a_day() {
        let s = State::new();
        let kind = |m: u16| State { clock_min: m, ..s }.phase().kind;
        assert_eq!(kind(120), PhaseKind::Night); // 02:00
        assert_eq!(kind(395), PhaseKind::Dawn); // 06:35
        assert_eq!(kind(425), PhaseKind::Wake); // 07:05
        assert_eq!(kind(720), PhaseKind::Day); // 12:00
        assert_eq!(kind(1150), PhaseKind::Dusk); // 19:10
        assert_eq!(kind(1300), PhaseKind::Night); // 21:40
    }

    #[test]
    fn dawn_progress_ramps() {
        let s = State::new();
        let p = |m: u16| State { clock_min: m, ..s }.phase().progress;
        assert_eq!(p(390), 0);
        assert!(p(405) > 100 && p(405) < 155); // halfway
        assert!(p(419) > 240);
    }

    #[test]
    fn update_wraps_minutes() {
        let mut s = State::new();
        update(&mut s, Event::SetClock(1500));
        assert_eq!(s.clock_min, 60);
    }
}
