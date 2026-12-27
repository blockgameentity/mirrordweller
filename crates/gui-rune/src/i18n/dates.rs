//! Dates as each language writes them: its own names, in its own order.

use super::language;
use chrono::{Datelike, NaiveDate};

/// The names a language has for its days, from Sunday, and its months.
struct Names {
    code: &'static str,
    days: [&'static str; 7],
    days_short: [&'static str; 7],
    months: [&'static str; 12],
    months_short: [&'static str; 12],
}

static NAMES: &[Names] = &[
    Names {
        code: "en",
        days: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
        days_short: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
        months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        months_short: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    },
    Names {
        code: "cs",
        days: ["Neděle", "Pondělí", "Úterý", "Středa", "Čtvrtek", "Pátek", "Sobota"],
        days_short: ["Ne", "Po", "Út", "St", "Čt", "Pá", "So"],
        months: ["ledna", "února", "března", "dubna", "května", "června", "července", "srpna", "září", "října", "listopadu", "prosince"],
        months_short: ["led", "úno", "bře", "dub", "kvě", "čen", "čec", "srp", "zář", "říj", "lis", "pro"],
    },
    Names {
        code: "de",
        days: ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"],
        days_short: ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"],
        months: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
        months_short: ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"],
    },
    Names {
        code: "es",
        days: ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
        days_short: ["dom", "lun", "mar", "mié", "jue", "vie", "sáb"],
        months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
        months_short: ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"],
    },
    Names {
        code: "fr",
        days: ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
        days_short: ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."],
        months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
        months_short: ["janv.", "févr.", "mars", "avril", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
    },
    Names {
        code: "ja",
        days: ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
        days_short: ["日", "月", "火", "水", "木", "金", "土"],
        months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    },
    Names {
        code: "ko",
        days: ["일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일"],
        days_short: ["일", "월", "화", "수", "목", "금", "토"],
        months: ["1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월"],
        months_short: ["1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월"],
    },
    Names {
        code: "pt",
        days: ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"],
        days_short: ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"],
        months: ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
        months_short: ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"],
    },
    Names {
        code: "ru",
        days: ["Воскресенье", "Понедельник", "Вторник", "Среда", "Четверг", "Пятница", "Суббота"],
        days_short: ["Вс", "Пн", "Вт", "Ср", "Чт", "Пт", "Сб"],
        months: ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"],
        months_short: ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"],
    },
    Names {
        code: "zh-CN",
        days: ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
        days_short: ["周日", "周一", "周二", "周三", "周四", "周五", "周六"],
        months: ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
        months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    },
    Names {
        code: "zh-TW",
        days: ["週日", "週一", "週二", "週三", "週四", "週五", "週六"],
        days_short: ["週日", "週一", "週二", "週三", "週四", "週五", "週六"],
        months: ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
        months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    },
];

/// Which parts of a date are written, and how fully.
#[derive(Clone, Copy)]
enum Form {
    /// "Saturday, 26 December 2026"
    Full,
    /// "Saturday, 26 December"
    FullNoYear,
    /// "26 December 2026"
    Date,
    /// "26 Dec 2026"
    Short,
    /// "26 Dec"
    ShortNoYear,
    /// "Sat 26 Dec"
    ShortDay,
}

/// The order and the marks between the parts, as a chrono pattern.
fn pattern(code: &str, form: Form) -> &'static str {
    use Form::{Date, Full, FullNoYear, Short, ShortDay, ShortNoYear};
    match (code, form) {
        ("ja" | "zh-CN" | "zh-TW", Full) => "%Y年%-m月%-d日 %A",
        ("ja" | "zh-CN" | "zh-TW", FullNoYear) => "%-m月%-d日 %A",
        ("ja" | "zh-CN" | "zh-TW", Date | Short) => "%Y年%-m月%-d日",
        ("ja" | "zh-CN" | "zh-TW", ShortNoYear) => "%-m月%-d日",
        ("ja", ShortDay) => "%-m月%-d日(%a)",
        ("zh-CN" | "zh-TW", ShortDay) => "%-m月%-d日 %a",
        ("ko", Full) => "%Y년 %-m월 %-d일 %A",
        ("ko", FullNoYear) => "%-m월 %-d일 %A",
        ("ko", Date | Short) => "%Y년 %-m월 %-d일",
        ("ko", ShortNoYear) => "%-m월 %-d일",
        ("ko", ShortDay) => "%-m월 %-d일 (%a)",
        ("de" | "cs", Full) => "%A, %-d. %B %Y",
        ("de" | "cs", FullNoYear) => "%A, %-d. %B",
        ("de" | "cs", Date) => "%-d. %B %Y",
        ("de" | "cs", Short) => "%-d. %b %Y",
        ("de" | "cs", ShortNoYear) => "%-d. %b",
        ("de" | "cs", ShortDay) => "%a %-d. %b",
        ("es" | "pt", Full) => "%A, %-d de %B de %Y",
        ("es" | "pt", FullNoYear) => "%A, %-d de %B",
        ("es" | "pt", Date) => "%-d de %B de %Y",
        ("fr", Full) => "%A %-d %B %Y",
        ("fr", FullNoYear) => "%A %-d %B",
        (_, Full) => "%A, %-d %B %Y",
        (_, FullNoYear) => "%A, %-d %B",
        (_, Date) => "%-d %B %Y",
        (_, Short) => "%-d %b %Y",
        (_, ShortNoYear) => "%-d %b",
        (_, ShortDay) => "%a %-d %b",
    }
}

/// `day` in the language in use, or in digits where the settings force them.
fn say(day: NaiveDate, form: Form) -> String {
    if super::moment::iso() { digits(language(), day, form) } else { write(language(), day, form) }
}

fn digits(code: &str, day: NaiveDate, form: Form) -> String {
    let at = day.weekday().num_days_from_sunday() as usize;
    match form {
        Form::Full => format!("{}, {}", names(code).days[at], day.format("%Y-%m-%d")),
        Form::FullNoYear => format!("{}, {}", names(code).days[at], day.format("%m-%d")),
        Form::Date | Form::Short => day.format("%Y-%m-%d").to_string(),
        Form::ShortNoYear => day.format("%m-%d").to_string(),
        Form::ShortDay => format!("{} {}", names(code).days_short[at], day.format("%m-%d")),
    }
}

fn names(code: &str) -> &'static Names {
    NAMES.iter().find(|names| names.code == code).unwrap_or(&NAMES[0])
}

fn write(code: &str, day: NaiveDate, form: Form) -> String {
    let names = names(code);
    let (weekday, month) = (day.weekday().num_days_from_sunday() as usize, day.month0() as usize);
    let pattern = pattern(code, form)
        .replace("%A", names.days[weekday])
        .replace("%a", names.days_short[weekday])
        .replace("%B", names.months[month])
        .replace("%b", names.months_short[month]);
    day.format(&pattern).to_string()
}

/// "Saturday, 26 December 2026"
#[must_use]
pub fn full(day: NaiveDate) -> String {
    say(day, Form::Full)
}

/// "Saturday, 26 December"
#[must_use]
pub fn full_no_year(day: NaiveDate) -> String {
    say(day, Form::FullNoYear)
}

/// "26 December 2026"
#[must_use]
pub fn date(day: NaiveDate) -> String {
    say(day, Form::Date)
}

/// "26 Dec 2026"
#[must_use]
pub fn short(day: NaiveDate) -> String {
    say(day, Form::Short)
}

/// "26 Dec"
#[must_use]
pub fn short_no_year(day: NaiveDate) -> String {
    say(day, Form::ShortNoYear)
}

/// "Sat 26 Dec"
#[must_use]
pub fn short_day(day: NaiveDate) -> String {
    say(day, Form::ShortDay)
}

/// "Saturday"
#[must_use]
pub fn weekday(day: NaiveDate) -> &'static str {
    names(language()).days[day.weekday().num_days_from_sunday() as usize]
}

/// "Sat"
#[must_use]
pub fn weekday_short(day: NaiveDate) -> &'static str {
    names(language()).days_short[day.weekday().num_days_from_sunday() as usize]
}

/// "December 2026", as a title.
#[must_use]
pub fn month(day: NaiveDate) -> String {
    capital(&month_in(language(), day))
}

/// `words` with a capital in front: many languages write days and months without one,
/// also where a heading wants it.
#[must_use]
pub fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn month_in(code: &str, day: NaiveDate) -> String {
    // Czech and Russian bend the month's name after a day; on its own it stands straight.
    const CS: [&str; 12] = [
        "leden", "únor", "březen", "duben", "květen", "červen", "červenec", "srpen", "září", "říjen", "listopad",
        "prosinec",
    ];
    const RU: [&str; 12] = [
        "Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь",
        "Декабрь",
    ];
    let at = day.month0() as usize;
    match code {
        "ja" | "zh-CN" | "zh-TW" => format!("{}年{}月", day.year(), day.month()),
        "ko" => format!("{}년 {}월", day.year(), day.month()),
        "cs" => format!("{} {}", CS[at], day.year()),
        "ru" => format!("{} {}", RU[at], day.year()),
        "es" | "pt" => format!("{} de {}", names(code).months[at], day.year()),
        _ => format!("{} {}", names(code).months[at], day.year()),
    }
}

#[cfg(test)]
mod tests {
    use super::{month_in, write, Form, NAMES};
    use chrono::NaiveDate;

    fn boxing_day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 26).unwrap()
    }

    #[test]
    fn every_language_has_its_own_names() {
        for (code, _) in super::super::LANGUAGES {
            assert!(NAMES.iter().any(|names| names.code == *code), "no names for {code}");
        }
    }

    #[test]
    fn a_date_reads_as_the_language_writes_it() {
        let day = boxing_day();
        assert_eq!(write("en", day, Form::Full), "Saturday, 26 December 2026");
        assert_eq!(write("de", day, Form::Full), "Samstag, 26. Dezember 2026");
        assert_eq!(write("fr", day, Form::Full), "samedi 26 décembre 2026");
        assert_eq!(write("es", day, Form::Date), "26 de diciembre de 2026");
        assert_eq!(write("ja", day, Form::ShortDay), "12月26日(土)");
        assert_eq!(write("ko", day, Form::Date), "2026년 12월 26일");
        assert_eq!(write("ru", day, Form::Date), "26 декабря 2026");
    }

    #[test]
    fn forced_digits_keep_the_weekday() {
        assert_eq!(super::digits("en", boxing_day(), Form::Full), "Saturday, 2026-12-26");
        assert_eq!(super::digits("de", boxing_day(), Form::ShortDay), "Sa 12-26");
        assert_eq!(super::digits("ja", boxing_day(), Form::Short), "2026-12-26");
    }

    #[test]
    fn a_month_on_its_own_is_not_bent() {
        assert_eq!(month_in("en", boxing_day()), "December 2026");
        assert_eq!(month_in("cs", boxing_day()), "prosinec 2026");
        assert_eq!(month_in("ru", boxing_day()), "Декабрь 2026");
        assert_eq!(month_in("zh-TW", boxing_day()), "2026年12月");
    }
}
