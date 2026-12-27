//! What VRChat answered a request with, or why it refused, in words for a person.

use serde_json::Value;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use crate::i18n::t;

/// The JSON of a successful answer, or the reason it was refused.
pub fn parse(status: i32, data: &str) -> Result<Value, String> {
    let json: Value = serde_json::from_str(data).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(json);
    }
    let reason = json
        .pointer("/error/message")
        .or_else(|| json.get("error"))
        .or_else(|| json.get("message"))
        .and_then(Value::as_str)
        .map(|text| text.trim_matches('"').trim())
        .filter(|text| !text.is_empty());
    Err(reason.map_or_else(|| refused(status), str::to_owned))
}

/// The same for a request that may not have reached VRChat.
pub fn read(response: Result<VrchatResponse, impl std::fmt::Display>) -> Result<Value, String> {
    let response = response.map_err(|error| error.to_string())?;
    parse(response.status, &response.data)
}

/// What a status means when VRChat gave no reason of its own.
pub fn refused(status: i32) -> String {
    match status {
        401 => t("ui.answer.signed_out", "VRChat wants you to sign in again."),
        403 => t("ui.answer.not_allowed", "Your account is not allowed to do this."),
        404 => t("ui.answer.gone", "VRChat could not find this. It may have been deleted."),
        429 => t("ui.answer.too_many", "Too many requests to VRChat. Try again in a minute."),
        500.. => t("ui.answer.trouble", "VRChat has a problem right now. Try again later."),
        _ => t("ui.answer.status", "VRChat answered with status {status}.").replace("{status}", &status.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_comes_before_the_status() {
        assert_eq!(parse(200, "{\"a\":1}").unwrap()["a"], 1);
        assert_eq!(parse(400, "{\"error\":{\"message\":\"\\\"No room\\\"\"}}").unwrap_err(), "No room");
        assert_eq!(parse(429, "").unwrap_err(), refused(429));
        assert_eq!(parse(502, "<html>").unwrap_err(), refused(500));
        assert!(refused(418).contains("418"));
    }
}
