//! Lexicographic big-endian key encoding, reverse-chronological time-series
//! keys, secondary index key builders, and VRChat timestamp/location helpers.

use std::borrow::Cow;
use std::ops::Bound;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};

/// Field separator used inside composite keys.
pub const SEP: u8 = 0x00;

/// Scope string used when an entry has no specific owner user ID.
pub const GLOBAL_SCOPE: &str = "global";

/// Namespace tag bytes inside multi-index partitions so primary records and
/// secondary indexes can never collide.
pub mod tags {
    pub const PRIMARY: u8 = b'r';
    pub const IDX_USER: u8 = b'u';
    pub const IDX_WORLD: u8 = b'w';
    pub const IDX_LOCATION: u8 = b'l';
    pub const IDX_KIND: u8 = b'k';
    pub const IDX_TYPE: u8 = b't';
    pub const IDX_SEEN: u8 = b's';
    pub const IDX_DISPLAY: u8 = b'd';
    pub const IDX_FOLDER: u8 = b'f';
    pub const IDX_ROOT: u8 = b'p';
    pub const IDX_RECENT: u8 = b'm';
    pub const IDX_ROLLUP: u8 = b'a';
    pub const IDX_FILE: u8 = b'i';
    pub const IDX_GROUP: u8 = b'g';
    pub const IDX_TAG: u8 = b'x';
}

/// Normalizes an owner scope string, mapping empty/whitespace to [`GLOBAL_SCOPE`].
#[must_use]
pub fn normalize_owner(owner: &str) -> &str {
    let trimmed = owner.trim();
    if trimmed.is_empty() {
        GLOBAL_SCOPE
    } else {
        trimmed
    }
}

/// Computes the legacy VRCX SQLite table prefix form (alphanumeric only, no `-`/`_`).
#[must_use]
pub fn user_table_prefix(user_id: &str) -> String {
    let mut prefix: String = user_id
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect();
    if prefix.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        prefix.insert(0, '_');
    }
    prefix
}

/// Escapes any embedded NUL byte so segment delimiters remain unambiguous.
/// Zero-allocation fast path when no NUL byte is present.
#[must_use]
pub fn sanitize_segment(s: &str) -> Cow<'_, str> {
    if s.as_bytes().contains(&SEP) {
        Cow::Owned(s.replace('\0', "\x01"))
    } else {
        Cow::Borrowed(s)
    }
}

/// Inverts a Unix millisecond timestamp so ascending lexicographic key order
/// yields newest-first (reverse-chronological) iteration.
#[inline]
#[must_use]
pub const fn invert_ts_ms(ts_ms: u64) -> u64 {
    u64::MAX - ts_ms
}

/// Recovers a Unix millisecond timestamp from its inverted representation.
#[inline]
#[must_use]
pub const fn uninvert_ts_ms(inv_ts_ms: u64) -> u64 {
    u64::MAX - inv_ts_ms
}

/// Converts a signed millisecond timestamp into a non-negative `u64`.
#[inline]
#[must_use]
pub const fn clamp_ts_ms(ts_ms: i64) -> u64 {
    if ts_ms < 0 {
        0
    } else {
        ts_ms as u64
    }
}

/// Produces a deterministic sequence number for migrated SQLite rows so
/// re-running a migration overwrites the exact same keys idempotently.
#[inline]
#[must_use]
pub const fn migrated_seq(table_tag: u16, rowid: i64) -> u64 {
    let id = if rowid < 0 { 0u64 } else { rowid as u64 };
    ((table_tag as u64) << 48) | (id & 0x0000_FFFF_FFFF_FFFF)
}

/// Produces a sequence number for live writes in a disjoint namespace from
/// migrated rows (top bit set).
#[inline]
#[must_use]
pub const fn live_seq(counter: u64) -> u64 {
    (0x8000_u64 << 48) | (counter & 0x0000_FFFF_FFFF_FFFF)
}

/// Builds an entity key: `<owner_scope>\0<entity_id>`.
#[must_use]
pub fn entity_key(owner: &str, entity_id: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let id = sanitize_segment(entity_id);
    let mut out = Vec::with_capacity(o.len() + 1 + id.len());
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(id.as_bytes());
    out
}

/// Builds the prefix matching all entity keys for `owner`: `<owner_scope>\0`.
#[must_use]
pub fn entity_prefix(owner: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let mut out = Vec::with_capacity(o.len() + 1);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out
}

/// Builds a tagged entity key: `<tag>\0<owner_scope>\0<entity_id>`.
#[must_use]
pub fn tagged_entity_key(tag: u8, owner: &str, entity_id: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let id = sanitize_segment(entity_id);
    let mut out = Vec::with_capacity(2 + o.len() + 1 + id.len());
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(id.as_bytes());
    out
}

/// Builds a tagged entity prefix: `<tag>\0<owner_scope>\0`.
#[must_use]
pub fn tagged_entity_prefix(tag: u8, owner: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let mut out = Vec::with_capacity(2 + o.len() + 1);
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out
}

/// Builds a composite key: `<tag>\0<owner_scope>\0<part_a>\0<part_b>`.
#[must_use]
pub fn composite_key(tag: u8, owner: &str, part_a: &str, part_b: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let a = sanitize_segment(part_a);
    let b = sanitize_segment(part_b);
    let mut out = Vec::with_capacity(2 + o.len() + 1 + a.len() + 1 + b.len());
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(a.as_bytes());
    out.push(SEP);
    out.extend_from_slice(b.as_bytes());
    out
}

/// Builds a composite prefix: `<tag>\0<owner_scope>\0<part_a>\0`.
#[must_use]
pub fn composite_prefix(tag: u8, owner: &str, part_a: &str) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let a = sanitize_segment(part_a);
    let mut out = Vec::with_capacity(2 + o.len() + 1 + a.len() + 1);
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(a.as_bytes());
    out.push(SEP);
    out
}

/// Builds a reverse-chronological time-series key:
/// `<owner_scope>\0<inv_ts_ms: u64 BE>\0<seq: u64 BE>`.
#[must_use]
pub fn ts_key(owner: &str, ts_ms: u64, seq: u64) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let mut out = Vec::with_capacity(o.len() + 1 + 8 + 1 + 8);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(&invert_ts_ms(ts_ms).to_be_bytes());
    out.push(SEP);
    out.extend_from_slice(&seq.to_be_bytes());
    out
}

/// Builds a prefix matching all time-series keys for `owner`.
#[must_use]
pub fn ts_prefix(owner: &str) -> Vec<u8> {
    entity_prefix(owner)
}

/// Builds a tagged reverse-chronological time-series key:
/// `<tag>\0<owner_scope>\0<inv_ts_ms: u64 BE>\0<seq: u64 BE>`.
#[must_use]
pub fn tagged_ts_key(tag: u8, owner: &str, ts_ms: u64, seq: u64) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let mut out = Vec::with_capacity(2 + o.len() + 1 + 8 + 1 + 8);
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(&invert_ts_ms(ts_ms).to_be_bytes());
    out.push(SEP);
    out.extend_from_slice(&seq.to_be_bytes());
    out
}

/// Builds a tagged reverse-chronological prefix: `<tag>\0<owner_scope>\0`.
#[must_use]
pub fn tagged_ts_prefix(tag: u8, owner: &str) -> Vec<u8> {
    tagged_entity_prefix(tag, owner)
}

/// Builds inclusive `(start, end)` bounds for a newest-first time range scan
/// where `from_ts_ms <= entry.ts_ms <= to_ts_ms`.
#[must_use]
pub fn tagged_ts_range(
    tag: u8,
    owner: &str,
    from_ts_ms: Option<u64>,
    to_ts_ms: Option<u64>,
) -> (Bound<Vec<u8>>, Bound<Vec<u8>>) {
    let start_ts = to_ts_ms.unwrap_or(u64::MAX);
    let end_ts = from_ts_ms.unwrap_or(0);
    let start = tagged_ts_key(tag, owner, start_ts, 0);
    let end = tagged_ts_key(tag, owner, end_ts, u64::MAX);
    (Bound::Included(start), Bound::Included(end))
}

/// Builds a secondary time-series index key:
/// `<tag>\0<owner_scope>\0<index_value>\0<inv_ts_ms: u64 BE>\0<seq: u64 BE>`.
#[must_use]
pub fn secondary_ts_key(tag: u8, owner: &str, idx_value: &str, ts_ms: u64, seq: u64) -> Vec<u8> {
    let o = sanitize_segment(normalize_owner(owner));
    let v = sanitize_segment(idx_value);
    let mut out = Vec::with_capacity(2 + o.len() + 1 + v.len() + 1 + 8 + 1 + 8);
    out.push(tag);
    out.push(SEP);
    out.extend_from_slice(o.as_bytes());
    out.push(SEP);
    out.extend_from_slice(v.as_bytes());
    out.push(SEP);
    out.extend_from_slice(&invert_ts_ms(ts_ms).to_be_bytes());
    out.push(SEP);
    out.extend_from_slice(&seq.to_be_bytes());
    out
}

/// Builds the prefix matching all secondary index entries for `(tag, owner, idx_value)`.
#[must_use]
pub fn secondary_ts_prefix(tag: u8, owner: &str, idx_value: &str) -> Vec<u8> {
    composite_prefix(tag, owner, idx_value)
}

/// Builds inclusive `(start, end)` bounds for a newest-first secondary index
/// range scan where `from_ts_ms <= entry.ts_ms <= to_ts_ms`.
#[must_use]
pub fn secondary_ts_range(
    tag: u8,
    owner: &str,
    idx_value: &str,
    from_ts_ms: Option<u64>,
    to_ts_ms: Option<u64>,
) -> (Bound<Vec<u8>>, Bound<Vec<u8>>) {
    let start_ts = to_ts_ms.unwrap_or(u64::MAX);
    let end_ts = from_ts_ms.unwrap_or(0);
    let start = secondary_ts_key(tag, owner, idx_value, start_ts, 0);
    let end = secondary_ts_key(tag, owner, idx_value, end_ts, u64::MAX);
    (Bound::Included(start), Bound::Included(end))
}

/// Decodes the trailing `<inv_ts_ms: 8 BE>\0<seq: 8 BE>` from any reverse-chrono key.
#[must_use]
pub fn decode_ts_key_tail(key: &[u8]) -> Option<(u64, u64)> {
    if key.len() < 17 {
        return None;
    }
    let tail = &key[key.len() - 17..];
    if tail[8] != SEP {
        return None;
    }
    let inv_ts = u64::from_be_bytes(tail[0..8].try_into().ok()?);
    let seq = u64::from_be_bytes(tail[9..17].try_into().ok()?);
    Some((uninvert_ts_ms(inv_ts), seq))
}

/// Extracts the `idx_value` segment from a secondary index key built with
/// [`secondary_ts_key`] (i.e. `<tag>\0<owner>\0<idx_value>\0<inv_ts:8>\0<seq:8>`).
#[must_use]
pub fn decode_secondary_idx_value(key: &[u8]) -> Option<&str> {
    if key.len() < 21 {
        return None;
    }
    let body = &key[..key.len() - 18]; // strip \0<inv_ts:8>\0<seq:8>
    let after_tag = body.strip_prefix(&[body[0], SEP])?;
    let sep_pos = after_tag.iter().position(|&b| b == SEP)?;
    std::str::from_utf8(&after_tag[sep_pos + 1..]).ok()
}

/// Parses an ISO-8601 / RFC-3339 or SQLite datetime string into Unix ms (`0` if empty/invalid).
#[must_use]
pub fn parse_iso_to_ms(value: &str) -> u64 {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return 0;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return clamp_ts_ms(dt.timestamp_millis());
    }
    for fmt in [
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return clamp_ts_ms(naive.and_utc().timestamp_millis());
        }
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        if let Some(naive) = date.and_hms_opt(0, 0, 0) {
            return clamp_ts_ms(naive.and_utc().timestamp_millis());
        }
    }
    0
}

/// Formats Unix milliseconds as an RFC-3339 UTC timestamp string with millisecond precision.
#[must_use]
pub fn ms_to_iso(ts_ms: u64) -> String {
    let ms = i64::try_from(ts_ms).unwrap_or(i64::MAX);
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// Returns the `YYYY-MM-DD` date prefix of an ISO timestamp string.
#[must_use]
pub fn date_part_iso(iso: &str) -> String {
    iso.get(..10).unwrap_or(iso).to_string()
}

/// Returns the local `YYYY-MM-DD` date string for `ts_ms` shifted by `offset_minutes`.
#[must_use]
pub fn local_day_from_ms(ts_ms: u64, offset_minutes: i32) -> String {
    let ms = i64::try_from(ts_ms).unwrap_or(0);
    let offset_secs = offset_minutes.saturating_mul(60);
    let offset =
        FixedOffset::east_opt(offset_secs).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&offset).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Extracts the VRChat `world_id` from a location string (e.g. `wrld_abc:123~friends(...)` -> `wrld_abc`).
#[must_use]
pub fn world_id_from_location(location: &str) -> &str {
    let trimmed = location.trim();
    if trimmed.is_empty() || trimmed == "traveling" || trimmed == "offline" || trimmed == "private"
    {
        return "";
    }
    trimmed.split(':').next().unwrap_or(trimmed)
}

/// Classifies a VRChat instance location into an access bucket matching VRCX-0's SQL helper.
#[must_use]
pub fn access_bucket(location: &str) -> &'static str {
    let loc = location.trim();
    if loc.is_empty() || loc == "offline" || loc == "traveling" {
        return "unknown";
    }
    if loc == "private" || loc.contains("~private(") {
        return "invite";
    }
    if loc.contains("~hidden(") {
        return "friends+";
    }
    if loc.contains("~friends(") {
        return "friends";
    }
    if loc.contains("~group(") {
        if loc.contains("~groupAccessType(public)") {
            return "group_public";
        }
        if loc.contains("~groupAccessType(plus)") {
            return "group+";
        }
        return "group";
    }
    if loc.starts_with("wrld_") {
        return "public";
    }
    "unknown"
}

/// Builds a case-insensitive substring check without allocating when empty.
#[must_use]
pub fn contains_ci(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(needle_lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_chrono_keys_sort_newest_first() {
        let k_old = tagged_ts_key(tags::PRIMARY, "usr_1", 1_000, 1);
        let k_mid = tagged_ts_key(tags::PRIMARY, "usr_1", 2_000, 1);
        let k_new_a = tagged_ts_key(tags::PRIMARY, "usr_1", 3_000, 1);
        let k_new_b = tagged_ts_key(tags::PRIMARY, "usr_1", 3_000, 2);

        let mut keys = vec![
            k_old.clone(),
            k_new_b.clone(),
            k_mid.clone(),
            k_new_a.clone(),
        ];
        keys.sort();
        assert_eq!(keys, vec![k_new_a, k_new_b, k_mid, k_old]);
    }

    #[test]
    fn ts_key_tail_round_trips() {
        let key = tagged_ts_key(tags::PRIMARY, "usr_abc", 1_700_000_123_456, 987654);
        assert_eq!(decode_ts_key_tail(&key), Some((1_700_000_123_456, 987654)));
    }

    #[test]
    fn secondary_index_key_decodes_value_and_ts() {
        let key = secondary_ts_key(tags::IDX_WORLD, "usr_1", "wrld_xyz", 555_000, 7);
        assert_eq!(decode_secondary_idx_value(&key), Some("wrld_xyz"));
        assert_eq!(decode_ts_key_tail(&key), Some((555_000, 7)));
    }

    #[test]
    fn ts_range_bounds_match_inclusive_window() {
        let (start, end) = tagged_ts_range(tags::PRIMARY, "usr_1", Some(1_500), Some(2_500));
        let k_1000 = tagged_ts_key(tags::PRIMARY, "usr_1", 1_000, 1);
        let k_1500 = tagged_ts_key(tags::PRIMARY, "usr_1", 1_500, 9);
        let k_2000 = tagged_ts_key(tags::PRIMARY, "usr_1", 2_000, 5);
        let k_2500 = tagged_ts_key(tags::PRIMARY, "usr_1", 2_500, 0);
        let k_3000 = tagged_ts_key(tags::PRIMARY, "usr_1", 3_000, 1);

        let in_range = |k: &Vec<u8>| {
            let after_start = match &start {
                Bound::Included(s) => k >= s,
                Bound::Excluded(s) => k > s,
                Bound::Unbounded => true,
            };
            let before_end = match &end {
                Bound::Included(e) => k <= e,
                Bound::Excluded(e) => k < e,
                Bound::Unbounded => true,
            };
            after_start && before_end
        };

        assert!(!in_range(&k_3000));
        assert!(in_range(&k_2500));
        assert!(in_range(&k_2000));
        assert!(in_range(&k_1500));
        assert!(!in_range(&k_1000));
    }

    #[test]
    fn iso_and_location_helpers() {
        let ms = parse_iso_to_ms("2026-03-15T12:34:56.789Z");
        assert!(ms > 0);
        assert_eq!(ms_to_iso(ms), "2026-03-15T12:34:56.789Z");
        assert_eq!(
            world_id_from_location("wrld_abc:12345~friends(usr_1)"),
            "wrld_abc"
        );
        assert_eq!(world_id_from_location("offline"), "");
        assert_eq!(access_bucket("wrld_abc:123~friends(usr_1)"), "friends");
        assert_eq!(access_bucket("wrld_abc:123~hidden(usr_1)"), "friends+");
        assert_eq!(access_bucket("wrld_abc:123~private(usr_1)"), "invite");
        assert_eq!(
            access_bucket("wrld_abc:123~group(grp_1)~groupAccessType(public)"),
            "group_public"
        );
        assert_eq!(access_bucket("wrld_abc:123"), "public");
        assert_eq!(user_table_prefix("usr_1234-5678"), "usr12345678");
    }
}
