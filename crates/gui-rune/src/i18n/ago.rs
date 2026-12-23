//! Relative times ("5 min ago", "in 2 days"), in the short style browsers use.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

/// "now", in the language in use.
#[must_use]
pub fn now() -> &'static str {
    now_in(super::locale::language())
}

/// `amount` units before now, or after it.
#[must_use]
pub fn relative(amount: i64, unit: Unit, future: bool) -> String {
    relative_in(super::locale::language(), amount, unit, future)
}

fn now_in(language: &str) -> &'static str {
    match language {
        "cs" => "nyní",
        "de" => "jetzt",
        "es" => "ahora",
        "fr" => "maintenant",
        "ja" => "今",
        "ko" => "지금",
        "pt" => "agora",
        "ru" => "сейчас",
        "zh-CN" => "现在",
        "zh-TW" => "現在",
        _ => "now",
    }
}

fn relative_in(language: &str, n: i64, unit: Unit, future: bool) -> String {
    // The words of a unit in minute, hour, day, month, year order.
    let word = |words: [&'static str; 5]| words[unit as usize];
    let one = n == 1;
    match language {
        "de" => {
            let units = word(if one {
                ["Min.", "Std.", "Tag", "Monat", "Jahr"]
            } else {
                ["Min.", "Std.", "Tagen", "Monaten", "Jahren"]
            });
            format!("{} {n} {units}", if future { "in" } else { "vor" })
        }
        "es" => {
            let units = word(if one {
                ["min", "h", "día", "mes", "año"]
            } else {
                ["min", "h", "días", "meses", "años"]
            });
            format!("{} {n} {units}", if future { "dentro de" } else { "hace" })
        }
        "fr" => {
            let units = word(["min", "h", "j", "mois", if one { "an" } else { "ans" }]);
            format!("{} {n} {units}", if future { "dans" } else { "il y a" })
        }
        "pt" => {
            let units = word(if one {
                ["min", "h", "dia", "mês", "ano"]
            } else {
                ["min", "h", "dias", "meses", "anos"]
            });
            format!("{} {n} {units}", if future { "em" } else { "há" })
        }
        "cs" => {
            let few = (1..=4).contains(&n);
            let day = match (future, one) {
                (false, true) => "dnem",
                (true, true) => "den",
                (true, false) if !few => "dní",
                _ => "dny",
            };
            let units = word(["min", "h", day, "měs.", if few { "r." } else { "l." }]);
            format!("{} {n} {units}", if future { "za" } else { "před" })
        }
        "ru" => {
            let teens = (11..=14).contains(&(n % 100));
            let year = if !teens && (1..=4).contains(&(n % 10)) { "г." } else { "л." };
            let units = word(["мин.", "ч.", "дн.", "мес.", year]);
            if future { format!("через {n} {units}") } else { format!("{n} {units} назад") }
        }
        "ja" => {
            let units = word(["分", "時間", "日", "か月", "年"]);
            format!("{n} {units}{}", if future { "後" } else { "前" })
        }
        "ko" => {
            let units = word(["분", "시간", "일", "개월", "년"]);
            format!("{n}{units} {}", if future { "후" } else { "전" })
        }
        "zh-CN" => {
            let units = word(["分钟", "小时", "天", "个月", "年"]);
            format!("{n}{units}{}", if future { "后" } else { "前" })
        }
        "zh-TW" => {
            let units = word(["分鐘", "小時", "天", "個月", "年"]);
            format!("{n} {units}{}", if future { "後" } else { "前" })
        }
        _ => {
            let units = word(if one {
                ["min", "hr", "day", "mth", "yr"]
            } else {
                ["min", "hr", "days", "mths", "yrs"]
            });
            if future { format!("in {n} {units}") } else { format!("{n} {units} ago") }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_words() {
        for (code, _) in crate::i18n::LANGUAGES {
            let said = relative_in(code, 5, Unit::Minute, false);
            assert_eq!(*code == "en", said == "5 min ago", "{code}: {said}");
            assert_eq!(*code == "en", now_in(code) == "now", "{code}");
        }
        assert_eq!(relative_in("ja", 3, Unit::Hour, false), "3 時間前");
        assert_eq!(relative_in("de", 1, Unit::Day, false), "vor 1 Tag");
        assert_eq!(relative_in("de", 2, Unit::Day, true), "in 2 Tagen");
        assert_eq!(relative_in("cs", 5, Unit::Day, true), "za 5 dní");
        assert_eq!(relative_in("ru", 11, Unit::Year, false), "11 л. назад");
        assert_eq!(relative_in("ru", 21, Unit::Year, false), "21 г. назад");
    }
}
