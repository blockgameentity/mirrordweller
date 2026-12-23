//! The one way a length of time is written, in the language in use.

/// The two largest units, seconds only under a minute: `2d 3h`, `1h 5m`, `9s`.
#[must_use]
pub fn text(ms: i64) -> String {
    write(ms, false, super::label)
}

/// The same for a running timer, which also counts seconds past a minute: `1m 5s`.
#[must_use]
pub fn precise(ms: i64) -> String {
    write(ms, true, super::label)
}

fn write<'a>(ms: i64, seconds: bool, label: impl Fn(&'a str) -> &'a str) -> String {
    let total = ms.max(0) / 1000;
    let parts = [
        (total / 86_400, "common.time_units_short.d"),
        (total % 86_400 / 3600, "common.time_units_short.h"),
        (total % 3600 / 60, "common.time_units_short.m"),
        (if seconds || total < 60 { total % 60 } else { 0 }, "common.time_units_short.s"),
    ];
    let shown: Vec<String> = parts
        .iter()
        .skip_while(|(value, _)| *value == 0)
        .take(2)
        .filter(|(value, _)| *value > 0)
        .map(|&(value, key)| format!("{value}{}", label(key)))
        .collect();
    if shown.is_empty() {
        format!("0{}", label("common.time_units_short.s"))
    } else {
        shown.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_largest_units_are_told() {
        for (ms, expected) in [(0, "0s"), (9_000, "9s"), (125_000, "2m"), (3_600_000, "1h"), (93_780_000, "1d 2h")] {
            assert_eq!(text(ms), expected);
        }
        assert_eq!(precise(65_000), "1m 5s");
    }

    /// Looked up by index, so no other test sees the language change.
    #[test]
    fn units_follow_the_language() {
        let japanese = crate::i18n::LANGUAGES.iter().position(|(code, _)| *code == "ja").unwrap();
        let label = |key| crate::i18n::locale::lookup_in(japanese, key).unwrap_or(key);
        assert_eq!(write(3_900_000, false, label), "1時間 5分");
        assert_eq!(write(9_000, false, label), "9秒");
    }
}
