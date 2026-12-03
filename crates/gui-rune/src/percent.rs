//! `encodeURIComponent`, as `vrchatWebUrls.ts` uses it.
//!
//! JavaScript leaves `A-Z a-z 0-9 - _ . ! ~ * ' ( )` alone and percent-encodes
//! every other byte of the UTF-8 form, in uppercase hex.

/// Whether the byte survives `encodeURIComponent` unescaped.
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
        )
}

/// `encodeURIComponent`.
#[must_use]
pub fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if is_unreserved(byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// `decodeURIComponent`, for the query values the relay link parses.
#[must_use]
pub fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                out.push((high * 16 + low) as u8);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    // The relay only ever sends well-formed UTF-8; anything else is replaced
    // rather than dropped, so the caller still sees something.
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unreserved_set_survives_and_everything_else_is_uppercase_hex() {
        assert_eq!(encode_component("wrld_abc-123.~*'()!"), "wrld_abc-123.~*'()!");
        assert_eq!(encode_component("a b"), "a%20b");
        assert_eq!(encode_component("/?&=#"), "%2F%3F%26%3D%23");
        assert_eq!(encode_component("é"), "%C3%A9");
        assert_eq!(encode_component(""), "");
    }

    #[test]
    fn decoding_is_the_inverse_and_tolerates_a_stray_percent() {
        assert_eq!(decode_component("a%20b"), "a b");
        assert_eq!(decode_component("%C3%A9"), "é");
        assert_eq!(decode_component("100%"), "100%");
        assert_eq!(decode_component("%zz"), "%zz");
        assert_eq!(decode_component("%4"), "%4");
        assert_eq!(decode_component(""), "");
    }
}

