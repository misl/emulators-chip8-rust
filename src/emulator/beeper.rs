//! The CHIP-8 beeper: one tone that is either on or off.
//!
//! The engine drives it. `LD ST, Vx` (Fx18) turns it on when the sound timer
//! is set above zero (and off when set to zero), and the 60 Hz timer tick
//! turns it off when the sound timer reaches zero. Implementations only
//! decide what "on" means: play a tone, light an indicator, record state, ...

pub trait Beeper {
    /// Whether the beeper is currently on.
    fn is_on(&self) -> bool;
    /// Turns the beeper on. Callers check `is_on` first.
    fn turn_on(&mut self);
    /// Turns the beeper off. Callers check `is_on` first.
    fn turn_off(&mut self);
}

/// A beeper that only remembers its state. It is the default, and is useful
/// in tests and on platforms without audio.
#[derive(Debug, Default)]
pub struct SilentBeeper {
    on: bool,
}

impl Beeper for SilentBeeper {
    fn is_on(&self) -> bool {
        self.on
    }

    fn turn_on(&mut self) {
        self.on = true;
    }

    fn turn_off(&mut self) {
        self.on = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_off() {
        assert!(!SilentBeeper::default().is_on());
    }

    #[test]
    fn turns_on_and_off() {
        let mut beeper = SilentBeeper::default();
        beeper.turn_on();
        assert!(beeper.is_on());
        beeper.turn_on();
        assert!(beeper.is_on());
        beeper.turn_off();
        assert!(!beeper.is_on());
    }
}
