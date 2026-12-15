//! The part of ceramickeys that decides things and touches nothing: which of
//! three kinds a key is, which sample each kind plays, and what the settings
//! file says. It never reads a device, plays a sound or prints.
//!
//! The rules are those of Ceramic Keys by Psyda
//! (<https://github.com/Psyda/CeramicKeys>), whose sound pack this plays: three
//! pools of samples, one for space, one for the big keys and one for every
//! other key; a sample is never played twice in a row; a key held down sounds
//! once.

pub mod pack;
pub mod settings;

/// The three kinds of key Ceramic Keys tells apart, each with its own pool of
/// samples. Which key was pressed is forgotten as soon as its kind is known:
/// nothing past [`classify`] ever sees a key code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    /// Every key that is not one of the others: letters, digits, arrows,
    /// function keys, modifiers.
    Letters,
    /// Shift, Enter, the keypad's Enter and plus, and Backspace.
    Big,
    /// The space bar.
    Space,
}

impl Pool {
    pub const ALL: [Pool; 3] = [Pool::Letters, Pool::Big, Pool::Space];

    /// The name a pool has in the settings file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Pool::Letters => "letters",
            Pool::Big => "big",
            Pool::Space => "space",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Pool> {
        Pool::ALL.into_iter().find(|pool| pool.name() == name)
    }
}

/// Says, where it is called, that a failure there is of no consequence, and
/// why. The reason is for whoever reads the call.
pub fn never_mind<T, E>(_failed_or_not: Result<T, E>, _why: &str) {}

// Key codes from linux/input-event-codes.h.
const KEY_BACKSPACE: u16 = 14;
const KEY_ENTER: u16 = 28;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_SPACE: u16 = 57;
const KEY_KPPLUS: u16 = 78;
const KEY_KPENTER: u16 = 96;
// The two ranges of codes that are buttons (of a mouse, a pad, a pen) and not
// keys of a keyboard.
const BUTTONS: core::ops::RangeInclusive<u16> = 0x100..=0x15f;
const MORE_BUTTONS: core::ops::RangeInclusive<u16> = 0x2c0..=0x2e7;

/// The kind of key a key code is, or `None` for what is not a key at all.
#[must_use]
pub fn classify(code: u16) -> Option<Pool> {
    if code == 0 || BUTTONS.contains(&code) || MORE_BUTTONS.contains(&code) {
        return None;
    }
    Some(match code {
        KEY_SPACE => Pool::Space,
        KEY_ENTER | KEY_KPENTER | KEY_BACKSPACE | KEY_LEFTSHIFT | KEY_RIGHTSHIFT | KEY_KPPLUS => Pool::Big,
        _ => Pool::Letters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_of_key() {
        assert_eq!(classify(KEY_SPACE), Some(Pool::Space));
        for big in [
            KEY_ENTER,
            KEY_KPENTER,
            KEY_BACKSPACE,
            KEY_LEFTSHIFT,
            KEY_RIGHTSHIFT,
            KEY_KPPLUS,
        ] {
            assert_eq!(classify(big), Some(Pool::Big));
        }
        // a, 1, F1, left arrow, left control
        for other in [30, 2, 59, 105, 29] {
            assert_eq!(classify(other), Some(Pool::Letters));
        }
    }

    #[test]
    fn a_button_is_not_a_key() {
        // nothing, the left mouse button, a pad's first button
        for code in [0, 0x110, 0x130, 0x2c0] {
            assert_eq!(classify(code), None);
        }
    }

    #[test]
    fn a_pool_is_found_by_its_name() {
        for pool in Pool::ALL {
            assert_eq!(Pool::from_name(pool.name()), Some(pool));
        }
        assert_eq!(Pool::from_name("off"), None);
    }
}
