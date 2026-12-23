//! The blink of somebody who may be going offline.

use rune::El;

use crate::state::State;

/// Five half blinks of 0.65 s, resting dim.
static BLINK: [rune::Beat; 6] = [
    rune::Beat::new(0.0),
    rune::Beat::new(0.65).opacity(0.6),
    rune::Beat::new(1.3),
    rune::Beat::new(1.95).opacity(0.6),
    rune::Beat::new(2.6),
    rune::Beat::new(3.25).opacity(0.6),
];

/// With effects reduced there is no blink and no dimming, as on the web.
pub fn blink(s: &State, element: El, leaving: bool) -> El {
    if !leaving || s.features.now.prefs.reduce_effects {
        return element;
    }
    element.sequence(rune::Sequence::new(&BLINK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blink_dips_three_times_and_rests_dim_after_about_three_seconds() {
        let beats: Vec<(f64, f32)> = BLINK.iter().map(|beat| (beat.at, beat.opacity)).collect();
        assert_eq!(
            beats,
            [(0.0, 1.0), (0.65, 0.6), (1.3, 1.0), (1.95, 0.6), (2.6, 1.0), (3.25, 0.6)]
        );
        assert!(!rune::Sequence::new(&BLINK).moves());
    }
}
