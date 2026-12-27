//! Makes the counted English sentences agree with their number. The shared tables hold one form
//! for every number, so without this the page says "1 worlds" and "3 print(s)".

/// The words the tables count, and what one of them is called.
const ONE: &[(&str, &str)] = &[
    ("apps", "app"),
    ("checks", "check"),
    ("connections", "connection"),
    ("days", "day"),
    ("digits", "digit"),
    ("domains", "domain"),
    ("entries", "entry"),
    ("events", "event"),
    ("favorites", "favorite"),
    ("friends", "friend"),
    ("groups", "group"),
    ("images", "image"),
    ("instances", "instance"),
    ("invites", "invite"),
    ("items", "item"),
    ("lines", "line"),
    ("members", "member"),
    ("notifications", "notification"),
    ("people", "person"),
    ("players", "player"),
    ("profiles", "profile"),
    ("results", "result"),
    ("roles", "role"),
    ("rules", "rule"),
    ("screenshots", "screenshot"),
    ("users", "user"),
    ("videos", "video"),
    ("visits", "visit"),
    ("worlds", "world"),
];

/// What follows the counted word and has to agree with it.
const AGREE: &[(&str, &str)] = &[
    ("are", "is"),
    ("were", "was"),
    ("have", "has"),
    ("point", "points"),
    ("share", "shares"),
    ("remain", "remains"),
];

/// Digits in threes, as the language in use writes them: `10,295`, `10.295`, `10\u{a0}295`.
/// Four digits stay together where a language keeps them so.
pub(super) fn grouped(digits: &str, language: &str) -> String {
    let (mark, from) = match language {
        "de" | "pt" => ('.', 4),
        "es" => ('.', 5),
        "fr" | "cs" | "ru" => ('\u{a0}', 4),
        _ => (',', 4),
    };
    if digits.len() < from || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return digits.to_owned();
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(digit);
    }
    out
}

/// `value` with `places` digits after the mark the language in use puts there: `1,234.5`,
/// `1.234,5`.
pub(super) fn decimal(value: f64, places: usize, language: &str) -> String {
    let written = format!("{value:.places$}");
    let (sign, digits) = written.strip_prefix('-').map_or(("", written.as_str()), |rest| ("-", rest));
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let whole = grouped(whole, language);
    let mark = if matches!(language, "de" | "es" | "fr" | "pt" | "cs" | "ru") { ',' } else { '.' };
    if part.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}{mark}{part}") }
}

/// The counted word stands at most this many words after its number.
const REACH: usize = 4;

fn swap(word: &str, pairs: &[(&str, &'static str)]) -> Option<String> {
    let bare = word.trim_end_matches(|c: char| !c.is_alphabetic());
    let (_, one) = pairs.iter().find(|(many, _)| *many == bare)?;
    Some(format!("{one}{}", &word[bare.len()..]))
}

/// The start of `rest`, which stands right after a 1, with its first counted word in the singular.
fn singular(rest: &str) -> String {
    // What comes after another number belongs to that one.
    let (rest, later) = rest.split_at(rest.find('{').unwrap_or(rest.len()));
    let mut words: Vec<String> = rest.split(' ').map(str::to_owned).collect();
    for at in 1..words.len().min(REACH + 1) {
        if let Some(one) = swap(&words[at], ONE) {
            words[at] = one;
            if let Some(next) = words.get_mut(at + 1) {
                if let Some(agreed) = swap(next, AGREE) {
                    *next = agreed;
                }
            }
            break;
        }
        // The sentence ends before anything was counted.
        if words[at].ends_with(['.', ',', ';', ':', '?']) {
            break;
        }
    }
    words.join(" ") + later
}

/// `template` with its nouns agreeing with the numbers in `values`; the placeholders stay.
pub(super) fn agree(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template.to_owned();
    // Whether the last number was a one, for the "(s)" that follows it.
    let mut one = false;
    while let Some(at) = rest.find(['{', '(']) {
        let tail = rest.split_off(at);
        out.push_str(&rest);
        if let Some(after) = tail.strip_prefix("(s)") {
            if !one {
                out.push('s');
            }
            rest = after.to_owned();
            continue;
        }
        let end = if tail.starts_with('{') { tail.find('}').map(|end| end + 1) } else { None };
        let Some(end) = end else {
            out.push_str(&tail[..1]);
            rest = tail[1..].to_owned();
            continue;
        };
        let (slot, after) = tail.split_at(end);
        out.push_str(slot);
        let value = values.iter().find(|(name, _)| *name == &slot[1..end - 1]).map(|(_, value)| *value);
        if let Some(number) = value.filter(|value| value.starts_with(|c: char| c.is_ascii_digit())) {
            one = number == "1";
        }
        rest = if value == Some("1") { singular(after) } else { after.to_owned() };
    }
    out.push_str(&rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{agree, decimal, grouped};

    fn says(template: &str, count: &str, wanted: &str) {
        let text = agree(template, &[("count", count)]).replace("{count}", count);
        assert_eq!(text, wanted);
    }

    #[test]
    fn one_of_something_is_singular() {
        says("{count} rules · On", "1", "1 rule · On");
        says("{count} rules · On", "2", "2 rules · On");
        says("{count} mutual friends", "1", "1 mutual friend");
        says("{count} recorded instance visits.", "1", "1 recorded instance visit.");
        says("{count} worlds are ready to share.", "1", "1 world is ready to share.");
        says("Skipped {count} worlds that could not be read", "1", "Skipped 1 world that could not be read");
        says("{count} people", "1", "1 person");
        says("{count} people", "21", "21 people");
    }

    #[test]
    fn decimals_follow_the_language() {
        assert_eq!(decimal(78.5, 1, "en"), "78.5");
        assert_eq!(decimal(78.5, 1, "de"), "78,5");
        assert_eq!(decimal(-1234.56, 1, "de"), "-1.234,6");
        assert_eq!(decimal(61200.0, 0, "ja"), "61,200");
    }

    #[test]
    fn long_numbers_are_grouped_as_the_language_does() {
        assert_eq!(grouped("295", "en"), "295");
        assert_eq!(grouped("10295", "en"), "10,295");
        assert_eq!(grouped("1234567", "de"), "1.234.567");
        assert_eq!(grouped("1234", "es"), "1234");
        assert_eq!(grouped("10295", "fr"), "10\u{a0}295");
        assert_eq!(grouped("3+", "en"), "3+");
    }

    #[test]
    fn a_bracketed_s_is_written_out() {
        says("Delete {count} item(s)?", "1", "Delete 1 item?");
        says("Delete {count} item(s)?", "3", "Delete 3 items?");
        says("Preview ({count} message(s))", "1", "Preview (1 message)");
        says("Preview ({count} message(s))", "0", "Preview (0 messages)");
    }

    #[test]
    fn only_the_word_that_is_counted_changes() {
        says("{count} selected. Other groups are still shown.", "1", "1 selected. Other groups are still shown.");
        says("and {count} more", "1", "and 1 more");
        let part = [("on", "1"), ("total", "2")];
        assert_eq!(agree("{on}/{total} rules", &part), "{on}/{total} rules");
        let two = [("name", "1 Lane"), ("count", "4")];
        assert_eq!(agree("{name} has {count} worlds", &two), "{name} has {count} worlds");
    }
}
