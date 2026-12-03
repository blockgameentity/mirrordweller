//! Data-table sizing, styles and date-time range maths, ported 1:1 from
//! `src/components/data-table/{columnSizing,dataTableStyles,dataTableColumnDndContext}.ts`
//! and `src/components/date-time-range-picker/dateTimeRange.ts`.

/// `DATA_TABLE_EMPTY_VALUE`.
pub const EMPTY_VALUE: &str = "—";

/// `COLUMN_SIZING_ROOT_ATTRIBUTE`.
pub const COLUMN_SIZING_ROOT_ATTRIBUTE: &str = "data-column-sizing-root";

/// `DATA_TABLE_ROW_CLASS_NAME`.
pub const ROW_CLASS: &str = "h-[var(--vrcx-0-table-row-height)] border-[var(--vrcx-0-table-divider)] hover:bg-[var(--vrcx-0-table-row-hover-surface)] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[var(--vrcx-0-table-row-focus)] has-aria-expanded:bg-[var(--vrcx-0-table-row-expanded-surface)] has-aria-expanded:hover:bg-[var(--vrcx-0-table-row-expanded-surface)] data-[state=expanded]:bg-[var(--vrcx-0-table-row-expanded-surface)] data-[state=expanded]:hover:bg-[var(--vrcx-0-table-row-expanded-surface)] data-[state=selected]:bg-[var(--vrcx-0-table-row-selected-surface)] data-[state=selected]:hover:bg-[var(--vrcx-0-table-row-selected-hover-surface)]";
/// `DATA_TABLE_HEADER_ROW_CLASS_NAME`.
pub const HEADER_ROW_CLASS: &str = "border-[var(--vrcx-0-table-divider)] hover:bg-transparent";
/// `DATA_TABLE_HEAD_CLASS_NAME`.
pub const HEAD_CLASS: &str = "h-[var(--vrcx-0-table-header-height)] px-[var(--vrcx-0-table-cell-padding-inline)] text-xs text-[var(--vrcx-0-table-header-foreground)]";
/// `DATA_TABLE_CELL_CLASS_NAME`.
pub const CELL_CLASS: &str = "text-content-primary px-[var(--vrcx-0-table-cell-padding-inline)] py-[var(--vrcx-0-table-cell-padding-block)] font-normal";
/// `DATA_TABLE_PRIMARY_CELL_CLASS_NAME`.
pub const PRIMARY_CELL_CLASS: &str = "font-medium";
/// `DATA_TABLE_METADATA_CELL_CLASS_NAME`.
pub const METADATA_CELL_CLASS: &str = "font-normal tabular-nums";
/// `DATA_TABLE_CONTROL_CELL_CLASS_NAME`.
pub const CONTROL_CELL_CLASS: &str = "text-content-tertiary !py-[var(--vrcx-0-table-control-cell-padding-block)] text-clip";
/// `DATA_TABLE_NUMERIC_HEADER_CLASS_NAME`.
pub const NUMERIC_HEADER_CLASS: &str = "text-right [&_[data-slot=table-head-content]]:justify-end";
/// `DATA_TABLE_NUMERIC_CELL_CLASS_NAME`.
pub const NUMERIC_CELL_CLASS: &str = "font-normal tabular-nums text-right";
/// `DATA_TABLE_STICKY_ACTION_HEADER_CLASS_NAME`.
pub const STICKY_ACTION_HEADER_CLASS: &str = "vrcx-0-table-header sticky top-0 right-0 z-20";
/// `DATA_TABLE_STICKY_ACTION_CELL_CLASS_NAME`.
pub const STICKY_ACTION_CELL_CLASS: &str = "vrcx-0-table-sticky-action sticky right-0 z-10 !py-[var(--vrcx-0-table-control-cell-padding-block)]";

/// `dataTableColumnDndDefaultState`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColumnDnd {
    pub enabled: bool,
    pub items: Vec<String>,
    pub has_table_store: bool,
}

/// `getColumnSizeVarName`: `/` and other non-word characters become `_`.
#[must_use]
pub fn column_size_var_name(column_id: &str) -> String {
    let mut sanitized = String::with_capacity(column_id.len());
    for ch in column_id.chars() {
        // `\w` in JS is `[A-Za-z0-9_]`, so anything else (including `-`) is kept
        // only because the class is `[^\w-]`; a dash survives.
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            sanitized.push(ch);
        } else {
            sanitized.push('_');
        }
    }
    format!("--vrcx-0-col-{sanitized}")
}

/// `getColumnSizeVar`.
#[must_use]
pub fn column_size_var(column_id: &str) -> String {
    format!("var({})", column_size_var_name(column_id))
}

/// A column and its size, which is all the layout maths needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SizedColumn {
    pub id: String,
    pub size: f32,
}

/// `getColumnSizeVars`.
#[must_use]
pub fn column_size_vars(columns: &[SizedColumn]) -> Vec<(String, String)> {
    columns
        .iter()
        .map(|column| {
            (
                column_size_var_name(&column.id),
                format!("{}px", format_size(column.size)),
            )
        })
        .collect()
}

/// `getColumnSizeSum`.
#[must_use]
pub fn column_size_sum(columns: &[SizedColumn]) -> String {
    if columns.is_empty() {
        return "0px".to_owned();
    }
    let parts: Vec<String> = columns
        .iter()
        .map(|column| column_size_var(&column.id))
        .collect();
    format!("calc({})", parts.join(" + "))
}

/// `getColumnGridLayout`.
#[must_use]
pub fn column_grid_layout(columns: &[SizedColumn], stretch_column_id: Option<&str>) -> (String, String) {
    let template = columns
        .iter()
        .map(|column| {
            if Some(column.id.as_str()) == stretch_column_id {
                format!("minmax({}, 1fr)", column_size_var(&column.id))
            } else {
                column_size_var(&column.id)
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    (template, column_size_sum(columns))
}

/// Formats a pixel size the way JavaScript's number-to-string does for the
/// integral sizes TanStack produces.
fn format_size(size: f32) -> String {
    if size.fract() == 0.0 && size.abs() < 1e15 {
        format!("{}", size as i64)
    } else {
        format!("{size}")
    }
}

/// `normalizeMinuteStep`: floored and clamped to 1..=60, else 1.
#[must_use]
pub fn normalize_minute_step(step: f64) -> u32 {
    let value = step.floor();
    if value.is_finite() && (1.0..=60.0).contains(&value) {
        value as u32
    } else {
        1
    }
}

/// `buildMinuteOptions`.
#[must_use]
pub fn minute_options(step: f64) -> Vec<String> {
    let step = normalize_minute_step(step);
    let mut options = Vec::new();
    let mut minute = 0;
    while minute < 60 {
        options.push(format!("{minute:02}"));
        minute += step;
    }
    options
}

/// `snapMinuteDown`.
#[must_use]
pub fn snap_minute_down(time: &str, step: f64) -> String {
    let safe_step = normalize_minute_step(step);
    let (hours, minutes) = split_time(time);
    let minute: u32 = minutes.parse().unwrap_or(0);
    let snapped = (minute / safe_step) * safe_step;
    format!("{hours}:{snapped:02}")
}

/// `slotEndTime`.
#[must_use]
pub fn slot_end_time(time: &str, step: f64) -> String {
    let safe_step = normalize_minute_step(step);
    let (hours, minutes) = split_time(&snap_minute_down(time, step));
    let minute: u32 = minutes.parse().unwrap_or(0);
    let end = (minute + safe_step - 1).min(59);
    format!("{hours}:{end:02}")
}

fn split_time(time: &str) -> (String, String) {
    let mut parts = time.split(':');
    let hours = parts.next().filter(|value| !value.is_empty()).unwrap_or("00");
    let minutes = parts.next().filter(|value| !value.is_empty()).unwrap_or("00");
    (hours.to_owned(), minutes.to_owned())
}

/// A wall-clock time, as the picker's `Date` carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
}

impl DateTime {
    /// From epoch milliseconds in UTC.
    #[must_use]
    pub fn from_millis(millis: i64) -> Option<Self> {
        use chrono::{Datelike as _, Timelike as _};
        let date = chrono::DateTime::from_timestamp_millis(millis)?;
        Some(Self {
            year: date.year(),
            month: date.month(),
            day: date.day(),
            hour: date.hour(),
            minute: date.minute(),
            second: date.second(),
            millisecond: date.timestamp_subsec_millis(),
        })
    }

    /// To epoch milliseconds in UTC.
    #[must_use]
    pub fn to_millis(self) -> Option<i64> {
        use chrono::{NaiveDate, TimeZone as _};
        let date = NaiveDate::from_ymd_opt(self.year, self.month, self.day)?;
        let naive = date.and_hms_milli_opt(
            self.hour.min(23),
            self.minute.min(59),
            self.second.min(59),
            self.millisecond.min(999),
        )?;
        chrono::Utc.from_utc_datetime(&naive).timestamp_millis().into()
    }

    fn with_time(self, hour: u32, minute: u32, second: u32, millisecond: u32) -> Self {
        Self {
            hour,
            minute,
            second,
            millisecond,
            ..self
        }
    }
}

/// `toTimeValue`.
#[must_use]
pub fn time_value(date: Option<DateTime>, fallback: &str) -> String {
    match date {
        Some(date) => format!("{:02}:{:02}", date.hour, date.minute),
        None => fallback.to_owned(),
    }
}

/// `stripTime`: midnight on the same day.
#[must_use]
pub fn strip_time(date: DateTime) -> DateTime {
    date.with_time(0, 0, 0, 0)
}

/// `combineDateTime`: the date with the given wall-clock time; an end-of-minute
/// time lands on `:59.999`.
#[must_use]
pub fn combine_date_time(date: DateTime, time: &str, end_of_minute: bool) -> DateTime {
    let mut parts = time.split(':');
    let hours: Option<u32> = parts.next().and_then(|value| value.parse().ok());
    let minutes: Option<u32> = parts.next().and_then(|value| value.parse().ok());
    date.with_time(
        hours.unwrap_or(0),
        minutes.unwrap_or(0),
        if end_of_minute { 59 } else { 0 },
        if end_of_minute { 999 } else { 0 },
    )
}

/// `buildDateTimeRange`: `(from, to)`, both absent when there is no start.
#[must_use]
pub fn date_time_range(
    from: Option<DateTime>,
    to: Option<DateTime>,
    start_time: &str,
    end_time: &str,
) -> (Option<DateTime>, Option<DateTime>) {
    let Some(from) = from else {
        return (None, None);
    };
    (
        Some(combine_date_time(from, start_time, false)),
        Some(combine_date_time(to.unwrap_or(from), end_time, true)),
    )
}

#[cfg(test)]
#[path = "datatable_tests.rs"]
mod tests;
