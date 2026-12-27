//! The one way a size is written.

/// Bytes and the units above them, each 1024 of the one before, as `language` writes them.
fn units(language: &str) -> [&'static str; 5] {
    match language {
        "fr" => ["o", "Ko", "Mo", "Go", "To"],
        "ru" => ["Б", "КБ", "МБ", "ГБ", "ТБ"],
        _ => ["B", "KB", "MB", "GB", "TB"],
    }
}

/// `MB` in the language in use.
#[must_use]
pub fn megabyte() -> &'static str {
    units(crate::i18n::language())[2]
}

/// Formats a byte count as `B`/`KB`/`MB`/`GB`/`TB`.
///
/// Whole numbers once the value reaches 10 (or for plain bytes), one decimal
/// below that.
#[must_use]
pub fn format_bytes(value: f64) -> String {
    let units = units(crate::i18n::language());
    if !value.is_finite() || value <= 0.0 {
        return format!("0 {}", units[0]);
    }
    let mut size = value;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let places = usize::from(size < 10.0 && unit > 0);
    format!("{} {}", crate::i18n::decimal(size, places), units[unit])
}

/// Always in megabytes to two places, for sizes that are compared.
#[must_use]
pub fn megabytes(value: f64) -> String {
    format!("{} {}", crate::i18n::decimal(value / 1_048_576.0, 2), megabyte())
}

/// Always in gigabytes to two places, as the game's own settings count them.
#[must_use]
pub fn gigabytes(value: f64) -> String {
    format!("{} {}", crate::i18n::decimal(value / 1_073_741_824.0, 2), units(crate::i18n::language())[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_invalid_values_are_zero_bytes() {
        assert_eq!(format_bytes(0.0), "0 B");
        assert_eq!(format_bytes(-5.0), "0 B");
        assert_eq!(format_bytes(f64::NAN), "0 B");
        assert_eq!(format_bytes(f64::INFINITY), "0 B");
    }

    #[test]
    fn units_follow_the_language() {
        assert_eq!(units("fr")[3], "Go");
        assert_eq!(units("ru")[2], "МБ");
        assert_eq!(units("de")[3], "GB");
    }

    #[test]
    fn bytes_are_whole_numbers() {
        assert_eq!(format_bytes(1.0), "1 B");
        assert_eq!(format_bytes(999.0), "999 B");
        assert_eq!(format_bytes(1023.0), "1,023 B");
    }

    #[test]
    fn kilobytes_switch_precision_at_ten() {
        assert_eq!(format_bytes(1024.0), "1.0 KB");
        assert_eq!(format_bytes(1536.0), "1.5 KB");
        assert_eq!(format_bytes(10.0 * 1024.0), "10 KB");
        assert_eq!(format_bytes(1024.0 * 1023.0), "1,023 KB");
    }

    #[test]
    fn megabytes_and_gigabytes() {
        assert_eq!(format_bytes(1024.0 * 1024.0), "1.0 MB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0), "1.0 GB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0 * 1024.0), "1.0 TB");
    }
}
