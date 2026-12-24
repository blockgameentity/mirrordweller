//! Compact binary (`postcard`) and JSON serialization helpers.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::store::Result;

/// Encodes a typed value into compact binary (`postcard`) format.
pub fn encode_bin<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    Ok(postcard::to_allocvec(value)?)
}

/// Decodes a typed value from compact binary (`postcard`) format.
pub fn decode_bin<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    Ok(postcard::from_bytes(bytes)?)
}

/// Encodes a typed value as UTF-8 JSON bytes.
pub fn encode_json<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(value)?)
}

/// Decodes a typed value from UTF-8 JSON bytes.
pub fn decode_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    Ok(serde_json::from_slice(bytes)?)
}

/// Decodes an untyped [`serde_json::Value`] from UTF-8 JSON bytes.
pub fn decode_json_value(bytes: &[u8]) -> Result<Value> {
    Ok(serde_json::from_slice(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct Sample {
        id: String,
        count: u64,
        flag: bool,
        note: Option<String>,
        tags: Vec<String>,
    }

    #[test]
    fn postcard_round_trip_is_exact_and_compact() {
        let value = Sample {
            id: "usr_12345678-90ab-cdef".into(),
            count: 42_000,
            flag: true,
            note: Some("こんにちは".into()),
            tags: vec!["vr".into(), "friend".into()],
        };
        let bin = encode_bin(&value).expect("encode_bin");
        let json = encode_json(&value).expect("encode_json");
        assert!(
            bin.len() < json.len(),
            "expected binary ({}) < json ({})",
            bin.len(),
            json.len()
        );
        let decoded: Sample = decode_bin(&bin).expect("decode_bin");
        assert_eq!(decoded, value);
    }

    #[test]
    fn json_round_trip_works() {
        let value = serde_json::json!({"hello": "world", "n": 7});
        let encoded = encode_json(&value).expect("encode_json");
        let decoded = decode_json_value(&encoded).expect("decode_json_value");
        assert_eq!(decoded, value);
    }
}
