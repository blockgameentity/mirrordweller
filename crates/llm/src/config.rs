pub(crate) const LEGACY_BASE_URL_CONFIG_KEY: &str = "assistant.baseUrl";
pub(crate) const LEGACY_API_KEY_CONFIG_KEY: &str = "assistant.apiKey";
pub(crate) const LEGACY_MODEL_CONFIG_KEY: &str = "assistant.model";

pub(crate) fn normalize_llm_base_url(raw: &str) -> String {
    let mut value = raw.trim().trim_end_matches('/').to_string();
    let lowered = value.to_ascii_lowercase();
    if lowered.ends_with("/chat/completions") {
        value.truncate(value.len() - "/chat/completions".len());
        value = value.trim_end_matches('/').to_string();
    }
    value
}

const API_KEY_OBFUSCATION_PREFIX: &str = "obf1:";
// Keys already saved were written with this; it cannot change.
const API_KEY_OBFUSCATION_MASK: &[u8] = b"vrcx-0-assistant";

// Obfuscation, NOT encryption: a static-XOR + hex transform so the key is not
// stored as readable plaintext in the local config table. It deters casual
// reading, not an attacker with the binary.
pub(crate) fn obfuscate_api_key(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    let body: String = plain
        .bytes()
        .enumerate()
        .map(|(index, byte)| {
            let masked = byte ^ API_KEY_OBFUSCATION_MASK[index % API_KEY_OBFUSCATION_MASK.len()];
            format!("{masked:02x}")
        })
        .collect();
    format!("{API_KEY_OBFUSCATION_PREFIX}{body}")
}

pub(crate) fn deobfuscate_api_key(stored: &str) -> String {
    // Keys saved before obfuscation existed carry no prefix — pass them through.
    let Some(body) = stored.strip_prefix(API_KEY_OBFUSCATION_PREFIX) else {
        return stored.to_string();
    };
    let decoded: Option<Vec<u8>> = (0..body.len())
        .step_by(2)
        .map(|index| {
            body.get(index..index + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect();
    let Some(bytes) = decoded else {
        return String::new();
    };
    let plain: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(index, byte)| {
            byte ^ API_KEY_OBFUSCATION_MASK[index % API_KEY_OBFUSCATION_MASK.len()]
        })
        .collect();
    String::from_utf8(plain).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llm_base_url_normalization_accepts_chat_completion_urls() {
        assert_eq!(
            normalize_llm_base_url(" https://api.openai.com/v1/chat/completions/ "),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            normalize_llm_base_url("http://127.0.0.1:1234/v1/"),
            "http://127.0.0.1:1234/v1"
        );
    }

    #[test]
    fn obfuscation_round_trips() {
        let key = "sk-проверка-🔑-test-12345";
        let stored = obfuscate_api_key(key);
        assert!(stored.starts_with(API_KEY_OBFUSCATION_PREFIX));
        assert!(!stored.contains("sk-"));
        assert_eq!(deobfuscate_api_key(&stored), key);
    }

    #[test]
    fn empty_key_stays_empty() {
        assert_eq!(obfuscate_api_key(""), "");
        assert_eq!(deobfuscate_api_key(""), "");
    }

    #[test]
    fn legacy_plaintext_passes_through() {
        assert_eq!(
            deobfuscate_api_key("sk-legacy-plaintext"),
            "sk-legacy-plaintext"
        );
    }
}
