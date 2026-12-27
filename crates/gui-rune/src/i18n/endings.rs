//! Writes out the endings a translation leaves open: "3 Gruppe(n)" is "3 Gruppen", and
//! "1 imagen(es)" is "1 imagen". English has its own way, in `count`.

/// What may stand in the brackets, as each language writes it. The rest is about a person,
/// "retiré(e)", or a unit, "(min)", and stays.
fn endings(language: &str) -> &'static [&'static str] {
    match language {
        "de" => &["s", "e", "n", "en", "er"],
        "es" => &["s", "es"],
        "fr" => &["s", "ont"],
        "pt" => &["s", "es", "ns", "ões", "aram"],
        _ => &[],
    }
}

/// Words that change before their ending: how the singular ends, what is in the brackets,
/// and how the plural ends.
const CHANGED: &[(&str, &str, &str)] = &[
    ("imagen", "es", "imágenes"),
    ("sera", "ont", "seront"),
    ("m", "ns", "ns"),
    ("ão", "ões", "ões"),
    ("falhou", "aram", "falharam"),
];

fn plural(out: &mut String, ending: &str) {
    let changed = CHANGED.iter().find(|(one, open, _)| *open == ending && out.ends_with(one));
    if let Some((one, _, many)) = changed {
        out.truncate(out.len() - one.len());
        out.push_str(many);
    } else {
        out.push_str(ending);
    }
}

/// The number in the slot `tail` starts with, when it holds one, and where the slot ends.
fn number<'a>(tail: &str, values: &[(&str, &'a str)]) -> Option<(&'a str, usize)> {
    let end = tail.find('}')?;
    let (_, value) = values.iter().find(|(name, _)| Some(*name) == tail.get(1..end))?;
    value.starts_with(|c: char| c.is_ascii_digit()).then_some((*value, end))
}

/// `template` with its open endings settled by the numbers in `values`; the placeholders stay.
pub(super) fn settle(template: &str, values: &[(&str, &str)], language: &str) -> String {
    let known = endings(language);
    if known.is_empty() || !template.contains('(') {
        return template.to_owned();
    }
    let single = |value: &str| value == "1" || (language == "fr" && value == "0");
    // A word before the first number belongs to that one.
    let first = template.match_indices('{').find_map(|(at, _)| number(&template[at..], values));
    let Some(mut one) = first.map(|(value, _)| single(value)) else { return template.to_owned() };
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(['{', '(']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some((value, end)) = number(tail, values) {
            one = single(value);
            out.push_str(&tail[..=end]);
            rest = &tail[end + 1..];
            continue;
        }
        let ending = tail.strip_prefix('(').and_then(|inner| inner.split_once(')')).map(|(ending, _)| ending);
        let after_word = out.ends_with(char::is_alphabetic);
        if let Some(ending) = ending.filter(|it| after_word && known.contains(it)) {
            if !one {
                plural(&mut out, ending);
            }
            rest = &tail[ending.len() + 2..];
            continue;
        }
        out.push_str(&tail[..1]);
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::settle;

    fn says(language: &str, template: &str, count: &str, wanted: &str) {
        let text = settle(template, &[("count", count)], language).replace("{count}", count);
        assert_eq!(text, wanted);
    }

    #[test]
    fn open_endings_follow_the_number() {
        says("de", "{count} Gruppe(n) verlassen?", "1", "1 Gruppe verlassen?");
        says("de", "{count} Gruppe(n) verlassen?", "3", "3 Gruppen verlassen?");
        says("de", "Vorschau ({count} Nachricht(en))", "2", "Vorschau (2 Nachrichten)");
        says("es", "{count} imagen(es)", "1", "1 imagen");
        says("es", "{count} imagen(es)", "4", "4 imágenes");
        says("es", "{count} elemento(s) importado(s)", "4", "4 elementos importados");
        says("fr", "{count} élément(s) sera(ont) ignoré(s).", "0", "0 élément sera ignoré.");
        says("fr", "{count} élément(s) sera(ont) ignoré(s).", "2", "2 éléments seront ignorés.");
        says("pt", "{count} item(ns)", "2", "2 itens");
        says("pt", "{count} reversão(ões) falhou(aram)", "2", "2 reversões falharam");
    }

    #[test]
    fn each_ending_takes_the_number_before_it() {
        let two = [("value", "Ada"), ("value2", "1"), ("value3", "2")];
        let template = "{value} {value2} Avatar(e), {value3} Rücksetzung(en)";
        assert_eq!(settle(template, &two, "de"), "{value} {value2} Avatar, {value3} Rücksetzungen");
    }

    #[test]
    fn what_no_number_decides_stays() {
        says("fr", "{count} retiré(e) des amis", "2", "2 retiré(e) des amis");
        says("de", "Dauer (s) {count}", "2", "Dauer (s) 2");
        says("cs", "{count} změnil(a) status", "2", "2 změnil(a) status");
        assert_eq!(settle("Kein(e) {value}", &[("value", "Rollen")], "de"), "Kein(e) {value}");
    }
}
