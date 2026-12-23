//! `formatBytes`, ported 1:1 from `src/shared/utils/formatBytes.ts`.

/// Formats a byte count as `B`/`KB`/`MB`/`GB`.
///
/// Whole numbers once the value reaches 10 (or for plain bytes), one decimal
/// below that.
#[must_use]
pub fn format_bytes(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0 B".to_owned();
    }
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = value;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if size >= 10.0 || unit == 0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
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
    fn bytes_are_whole_numbers() {
        assert_eq!(format_bytes(1.0), "1 B");
        assert_eq!(format_bytes(999.0), "999 B");
        assert_eq!(format_bytes(1023.0), "1023 B");
    }

    #[test]
    fn kilobytes_switch_precision_at_ten() {
        assert_eq!(format_bytes(1024.0), "1.0 KB");
        assert_eq!(format_bytes(1536.0), "1.5 KB");
        assert_eq!(format_bytes(10.0 * 1024.0), "10 KB");
        assert_eq!(format_bytes(1024.0 * 1023.0), "1023 KB");
    }

    #[test]
    fn megabytes_and_gigabytes() {
        assert_eq!(format_bytes(1024.0 * 1024.0), "1.0 MB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0), "1.0 GB");
        // The unit list stops at GB, so terabytes stay gigabytes.
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0 * 1024.0), "1024 GB");
    }
}
