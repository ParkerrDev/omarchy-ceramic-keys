//! Which pool each sample of the pack belongs to, and which sample is played
//! next.

use crate::Pool;

/// Where a sample stands: the pool it plays in (`None` when it is switched
/// off) and how loud it is beside the others, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assignment {
    pub pool: Option<Pool>,
    pub volume: f32,
}

/// What Ceramic Keys does with each file of its pack until told otherwise.
/// The letters are its polished `key01` to `key11`; the rest of the `key`
/// files and the three `letter` ones are there but off ("not as polished", in
/// its author's words); a file it does not know, one you added, is a letter.
#[must_use]
pub fn default_assignment(file: &str) -> Assignment {
    let pool = match file {
        "key12.mp3" | "key13.mp3" | "key14.mp3" | "key15.mp3" | "key17.mp3" | "key18.mp3" | "letter_1.wav" | "letter_2.wav"
        | "letter_3.wav" => None,
        "backspace01.mp3"
        | "backspace02.mp3"
        | "backspace03.mp3"
        | "backspace04.mp3"
        | "backspace05.mp3"
        | "enter01.mp3"
        | "enter02.mp3"
        | "enter03.mp3"
        | "porcelain-enter1.wav"
        | "porcelain-enter2.wav"
        | "porcelain-enter3.wav" => Some(Pool::Big),
        "space01.mp3"
        | "space02.mp3"
        | "space03.mp3"
        | "porcelain-space1.wav"
        | "porcelain-space2.wav"
        | "porcelain-space3.wav" => Some(Pool::Space),
        _ => Some(Pool::Letters),
    };
    Assignment { pool, volume: 1.0 }
}

/// How many values to drop from the front of a sample so that its sound
/// starts at once: the quiet before the click, less a quarter of a
/// millisecond of it so that the click keeps its own beginning.
///
/// `samples` holds `channels` values for each moment, `rate` moments a second.
/// The click starts where a value first reaches a fiftieth of the loudest.
#[must_use]
pub fn lead_in(samples: &[f32], channels: usize, rate: u32) -> usize {
    let loudest = samples.iter().fold(0.0_f32, |most, value| most.max(value.abs()));
    if channels == 0 || loudest <= 0.0 {
        return 0;
    }
    let Some(first) = samples.iter().position(|value| value.abs() >= loudest * 0.02) else {
        return 0;
    };
    let moment = first.checked_div(channels).unwrap_or(0);
    let kept = usize::try_from(rate.checked_div(4000).unwrap_or(0)).unwrap_or(0);
    moment.saturating_sub(kept).saturating_mul(channels)
}

/// Chooses the next sample of a pool: any of them but the one that pool
/// played last.
#[derive(Debug)]
pub struct Picker {
    state: u64,
    letters: Option<usize>,
    big: Option<usize>,
    space: Option<usize>,
}

impl Picker {
    /// A picker whose choices follow from `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Picker {
        // The generator stays at zero for ever if it starts there.
        let state = if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed };
        Picker {
            state,
            letters: None,
            big: None,
            space: None,
        }
    }

    /// The pools were made anew: what each played last means nothing now.
    pub fn forget(&mut self) {
        self.letters = None;
        self.big = None;
        self.space = None;
    }

    fn last(&mut self, pool: Pool) -> &mut Option<usize> {
        match pool {
            Pool::Letters => &mut self.letters,
            Pool::Big => &mut self.big,
            Pool::Space => &mut self.space,
        }
    }

    // xorshift64: enough to shuffle a dozen samples, and nothing to depend on.
    fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn below(&mut self, bound: usize) -> usize {
        let Ok(wide) = u64::try_from(bound) else { return 0 };
        let drawn = self.next().checked_rem(wide).unwrap_or(0);
        usize::try_from(drawn).unwrap_or(0)
    }

    /// Which of a pool's `len` samples to play now, or `None` for an empty
    /// pool. Never the one it gave last for this pool, unless it has only one.
    pub fn pick(&mut self, pool: Pool, len: usize) -> Option<usize> {
        let choice = match (len, *self.last(pool)) {
            (0, _) => return None,
            (1, _) => 0,
            (_, Some(last)) if last < len => {
                // One of the others: a draw among one fewer, stepped past the last.
                let drawn = self.below(len.saturating_sub(1));
                if drawn >= last { drawn.saturating_add(1) } else { drawn }
            }
            _ => self.below(len),
        };
        *self.last(pool) = Some(choice);
        Some(choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_covers_all_three_groups() {
        for (kind, count, pool) in [("key", 7, Pool::Letters), ("enter", 3, Pool::Big), ("space", 3, Pool::Space)] {
            for number in 1..=count {
                let name = format!("porcelain-{kind}{number}.wav");
                assert_eq!(default_assignment(&name).pool, Some(pool));
                assert!(std::path::Path::new("porcelain").join(name).is_file());
            }
        }
    }

    #[test]
    fn the_pack_as_its_author_set_it() {
        assert_eq!(default_assignment("key01.mp3").pool, Some(Pool::Letters));
        assert_eq!(default_assignment("key11.mp3").pool, Some(Pool::Letters));
        assert_eq!(default_assignment("key12.mp3").pool, None);
        assert_eq!(default_assignment("key18.mp3").pool, None);
        assert_eq!(default_assignment("letter_2.wav").pool, None);
        assert_eq!(default_assignment("backspace05.mp3").pool, Some(Pool::Big));
        assert_eq!(default_assignment("enter03.mp3").pool, Some(Pool::Big));
        assert_eq!(default_assignment("space02.mp3").pool, Some(Pool::Space));
        assert_eq!(default_assignment("my-own.ogg").pool, Some(Pool::Letters));
        assert!((default_assignment("key01.mp3").volume - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_quiet_before_a_click_is_dropped() {
        // Stereo at 48 kHz: 480 moments (10 ms) of near silence, then the click.
        let mut sample = vec![0.001_f32; 960];
        sample.extend([0.9, -0.9, 0.5, -0.5]);
        // A quarter of a millisecond is 12 moments: 468 are dropped, 24 values kept before the click.
        assert_eq!(lead_in(&sample, 2, 48_000), 936);
        // One that starts at once loses nothing.
        assert_eq!(lead_in(&[0.8, 0.8, 0.1, 0.1], 2, 48_000), 0);
        // Nothing but silence, or nothing at all, is left as it is.
        assert_eq!(lead_in(&[0.0; 64], 2, 48_000), 0);
        assert_eq!(lead_in(&[], 2, 48_000), 0);
        assert_eq!(lead_in(&[0.5; 8], 0, 48_000), 0);
        // What is dropped is whole moments: never half of a stereo pair.
        let mut odd = vec![0.0_f32; 101];
        odd.push(1.0);
        assert_eq!(lead_in(&odd, 2, 48_000) % 2, 0);
    }

    #[test]
    fn never_the_same_sample_twice_in_a_row() {
        for seed in [1, 2, 3, 0, u64::MAX] {
            let mut picker = Picker::new(seed);
            let mut before = None;
            for _ in 0..2000 {
                let now = picker.pick(Pool::Letters, 11);
                assert!(now.is_some_and(|n| n < 11));
                assert_ne!(now, before);
                before = now;
            }
        }
    }

    #[test]
    fn every_sample_gets_its_turn() {
        let mut picker = Picker::new(7);
        let mut played = [0_u32; 11];
        for _ in 0..5000 {
            let now = picker.pick(Pool::Letters, 11).unwrap_or(0);
            if let Some(count) = played.get_mut(now) {
                *count = count.saturating_add(1);
            }
        }
        // 5000 over 11 is about 450 each: none is starved and none is favoured.
        assert!(played.iter().all(|&count| (300..=600).contains(&count)), "{played:?}");
    }

    #[test]
    fn small_pools() {
        let mut picker = Picker::new(5);
        assert_eq!(picker.pick(Pool::Space, 0), None);
        assert_eq!(picker.pick(Pool::Space, 1), Some(0));
        assert_eq!(picker.pick(Pool::Space, 1), Some(0));
        // Two samples take turns.
        let first = picker.pick(Pool::Big, 2);
        let second = picker.pick(Pool::Big, 2);
        assert_ne!(first, second);
        assert_eq!(picker.pick(Pool::Big, 2), first);
    }

    #[test]
    fn each_pool_remembers_its_own_last() {
        let mut picker = Picker::new(9);
        let letters = picker.pick(Pool::Letters, 3);
        // What space plays does not free letters to repeat itself.
        for _ in 0..20 {
            assert!(picker.pick(Pool::Space, 3).is_some());
        }
        assert_ne!(picker.pick(Pool::Letters, 3), letters);
    }

    #[test]
    fn a_pool_that_shrank_is_not_led_out_of_bounds() {
        let mut picker = Picker::new(11);
        for _ in 0..50 {
            assert!(picker.pick(Pool::Letters, 11).is_some());
        }
        for _ in 0..200 {
            assert!(picker.pick(Pool::Letters, 3).is_some_and(|n| n < 3));
        }
        picker.forget();
        assert!(picker.pick(Pool::Letters, 3).is_some_and(|n| n < 3));
    }
}
