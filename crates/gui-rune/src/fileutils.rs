//! Small shared helpers, ported 1:1 from
//! `src/shared/utils/{fileUtils,urlUtils,concurrency,structuralEqual,csv,json,record,dataDirectoryPath}.ts`.

use serde_json::Value;

/// `extractFileId`: the first `file_[0-9A-Za-z-]+` run, or empty.
#[must_use]
pub fn extract_file_id(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index + 5 <= bytes.len() {
        if &bytes[index..index + 5] == b"file_" {
            let start = index;
            let mut end = index + 5;
            while end < bytes.len() {
                let byte = bytes[end];
                if byte.is_ascii_alphanumeric() || byte == b'-' {
                    end += 1;
                } else {
                    break;
                }
            }
            return value[start..end].to_owned();
        }
        index += 1;
    }
    String::new()
}

/// `extractFileVersion`: the digits after `/file_xxx/`.
#[must_use]
pub fn extract_file_version(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'/' {
            index += 1;
            continue;
        }
        // `/file_<id>/<digits>`
        let id_start = index + 1;
        if bytes.len() >= id_start + 5 && &bytes[id_start..id_start + 5] == b"file_" {
            let mut cursor = id_start + 5;
            while cursor < bytes.len() && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'-') {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'/' {
                let digits_start = cursor + 1;
                let mut end = digits_start;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
                if end > digits_start {
                    return value[digits_start..end].to_owned();
                }
            }
            index = cursor;
            continue;
        }
        index += 1;
    }
    String::new()
}

/// `extractVariantVersion`: the `v` query parameter, or `"0"`.
#[must_use]
pub fn extract_variant_version(url: &str) -> String {
    if url.is_empty() {
        return "0".to_owned();
    }
    let Some(query) = url.split_once('?').map(|(_, query)| query) else {
        return "0".to_owned();
    };
    let query = query.split('#').next().unwrap_or(query);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key == "v" && !value.is_empty() {
            return value.to_owned();
        }
    }
    "0".to_owned()
}

/// `getFaviconUrl`: DuckDuckGo's icon service for the URL's host.
#[must_use]
pub fn favicon_url(resource: Option<&str>) -> String {
    let Some(resource) = resource.filter(|value| !value.is_empty()) else {
        return String::new();
    };
    let host = match url_host(resource) {
        Some(host) if !host.is_empty() => host,
        _ => return String::new(),
    };
    format!("https://icons.duckduckgo.com/ip2/{host}.ico")
}

/// The `host` of an absolute URL (`new URL(...).host`).
fn url_host(value: &str) -> Option<String> {
    let (scheme, rest) = value.split_once("://")?;
    if scheme.is_empty() {
        return None;
    }
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    // `host` keeps the port and drops the userinfo.
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    if authority.is_empty() {
        return None;
    }
    Some(authority.to_owned())
}

/// `replaceVrcPackageUrl`: the API host becomes the website host.
#[must_use]
pub fn replace_vrchat_package_url(url: Option<&str>) -> String {
    let Some(url) = url.filter(|value| !value.is_empty()) else {
        return String::new();
    };
    url.replace("https://api.vrchat.cloud/", "https://vrchat.com/")
}

/// `needsCsvQuotes`: a comma, a quote, or any control character.
#[must_use]
pub fn needs_csv_quotes(text: &str) -> bool {
    text.contains(',')
        || text.contains('"')
        || text.chars().any(|c| (c as u32) <= 31)
}

/// `formatCsvField`.
#[must_use]
pub fn format_csv_field(value: Option<&Value>) -> String {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return String::new();
    };
    let text = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if needs_csv_quotes(&text) {
        return format!("\"{}\"", text.replace('"', "\"\""));
    }
    text
}

/// `formatCsvRow`.
#[must_use]
pub fn format_csv_row(row: Option<&Value>, fields: &[&str]) -> String {
    fields
        .iter()
        .map(|field| format_csv_field(row.and_then(|row| row.get(*field))))
        .collect::<Vec<_>>()
        .join(",")
}

/// `safeJsonParse`: `None` for empty input or invalid JSON.
#[must_use]
pub fn safe_json_parse(value: &str) -> Option<Value> {
    if value.is_empty() {
        return None;
    }
    serde_json::from_str(value).ok()
}

/// `isRecord`: a JSON object.
#[must_use]
pub fn is_record(value: &Value) -> bool {
    value.is_object()
}

/// `dataDirectoryPathForDisplay`: strips the Windows extended-path prefixes.
#[must_use]
pub fn data_directory_path_for_display(value: Option<&str>) -> String {
    const EXTENDED: &str = r"\\?\";
    const EXTENDED_UNC: &str = r"\\?\UNC\";
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return "-".to_owned();
    };
    if let Some(rest) = value.strip_prefix(EXTENDED_UNC) {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = value.strip_prefix(EXTENDED) {
        return rest.to_owned();
    }
    value.to_owned()
}

/// `structuralEqual`: deep equality over JSON values.
///
/// `serde_json` already gives the same shape of comparison for JSON data, and
/// object keys are ordered, so a plain `==` is the port.
#[must_use]
pub fn structural_equal(left: &Value, right: &Value) -> bool {
    left == right
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn file_ids_are_extracted() {
        // The character class is `[0-9A-Za-z-]`, so the underscore ends the id.
        assert_eq!(extract_file_id("file_abc-123_def"), "file_abc-123");
        assert_eq!(
            extract_file_id("https://x/file_abc123/4/download"),
            "file_abc123"
        );
        assert_eq!(extract_file_id("no id here"), "");
        assert_eq!(extract_file_id("file_"), "file_");
        assert_eq!(extract_file_id(""), "");
        // The first match wins.
        assert_eq!(extract_file_id("file_a file_b"), "file_a");
        // Underscores end the run, as the character class does.
        assert_eq!(extract_file_id("file_a_b"), "file_a");
    }

    #[test]
    fn file_versions_are_extracted() {
        assert_eq!(extract_file_version("/file_abc/4/download"), "4");
        assert_eq!(
            extract_file_version("https://api.vrchat.cloud/api/1/file/file_x1/12/file"),
            "12"
        );
        assert_eq!(extract_file_version("/file_abc/"), "");
        assert_eq!(extract_file_version("/file_abc/notanumber"), "");
        assert_eq!(extract_file_version("no version"), "");
        assert_eq!(extract_file_version(""), "");
    }

    #[test]
    fn variant_versions_come_from_the_query() {
        assert_eq!(extract_variant_version("https://x/y?v=3"), "3");
        assert_eq!(extract_variant_version("https://x/y?a=1&v=7&b=2"), "7");
        assert_eq!(extract_variant_version("https://x/y?v=3#frag"), "3");
        assert_eq!(extract_variant_version("https://x/y?v="), "0");
        assert_eq!(extract_variant_version("https://x/y"), "0");
        assert_eq!(extract_variant_version(""), "0");
        assert_eq!(extract_variant_version("not a url"), "0");
    }

    #[test]
    fn favicons_use_the_host() {
        assert_eq!(
            favicon_url(Some("https://example.com/path")),
            "https://icons.duckduckgo.com/ip2/example.com.ico"
        );
        // The port is part of `host`.
        assert_eq!(
            favicon_url(Some("https://example.com:8080/x")),
            "https://icons.duckduckgo.com/ip2/example.com:8080.ico"
        );
        // Userinfo is not.
        assert_eq!(
            favicon_url(Some("https://user:pw@example.com/x")),
            "https://icons.duckduckgo.com/ip2/example.com.ico"
        );
        assert_eq!(favicon_url(None), "");
        assert_eq!(favicon_url(Some("")), "");
        assert_eq!(favicon_url(Some("not a url")), "");
        assert_eq!(favicon_url(Some("https://")), "");
    }

    #[test]
    fn the_vrchat_package_url_is_rewritten() {
        assert_eq!(
            replace_vrchat_package_url(Some("https://api.vrchat.cloud/api/1/file")),
            "https://vrchat.com/api/1/file"
        );
        assert_eq!(replace_vrchat_package_url(Some("https://x")), "https://x");
        assert_eq!(replace_vrchat_package_url(None), "");
        assert_eq!(replace_vrchat_package_url(Some("")), "");
    }

    #[test]
    fn csv_fields_quote_when_needed() {
        assert!(!needs_csv_quotes("plain"));
        assert!(needs_csv_quotes("a,b"));
        assert!(needs_csv_quotes("a\"b"));
        assert!(needs_csv_quotes("a\nb"));
        assert!(needs_csv_quotes("a\tb"));
        assert!(!needs_csv_quotes(""));

        assert_eq!(format_csv_field(Some(&json!("plain"))), "plain");
        assert_eq!(format_csv_field(Some(&json!("a,b"))), "\"a,b\"");
        assert_eq!(format_csv_field(Some(&json!("a\"b"))), "\"a\"\"b\"");
        assert_eq!(format_csv_field(Some(&json!(42))), "42");
        assert_eq!(format_csv_field(Some(&json!(null))), "");
        assert_eq!(format_csv_field(None), "");
    }

    #[test]
    fn csv_rows_follow_the_field_order() {
        let row = json!({ "a": "x,y", "b": 2 });
        assert_eq!(format_csv_row(Some(&row), &["a", "b", "c"]), "\"x,y\",2,");
        assert_eq!(format_csv_row(None, &["a", "b"]), ",");
        assert_eq!(format_csv_row(Some(&row), &[]), "");
    }

    #[test]
    fn json_parsing_is_safe() {
        assert_eq!(safe_json_parse("{\"a\":1}"), Some(json!({ "a": 1 })));
        assert_eq!(safe_json_parse("[1,2]"), Some(json!([1, 2])));
        assert_eq!(safe_json_parse("nope"), None);
        assert_eq!(safe_json_parse(""), None);
        assert!(is_record(&json!({})));
        assert!(!is_record(&json!([])));
        assert!(!is_record(&json!(null)));
        assert!(!is_record(&json!(1)));
    }

    #[test]
    fn data_directory_paths_are_unwrapped() {
        assert_eq!(data_directory_path_for_display(None), "-");
        assert_eq!(data_directory_path_for_display(Some("")), "-");
        assert_eq!(
            data_directory_path_for_display(Some(r"C:\VRCX")),
            r"C:\VRCX"
        );
        assert_eq!(
            data_directory_path_for_display(Some(r"\\?\C:\VRCX")),
            r"C:\VRCX"
        );
        // The UNC prefix becomes a plain UNC path.
        assert_eq!(
            data_directory_path_for_display(Some(r"\\?\UNC\server\share")),
            r"\\server\share"
        );
    }

    #[test]
    fn structural_equality_is_deep() {
        assert!(structural_equal(&json!({ "a": [1, { "b": 2 }] }), &json!({ "a": [1, { "b": 2 }] })));
        assert!(!structural_equal(&json!({ "a": 1 }), &json!({ "a": 2 })));
        assert!(!structural_equal(&json!({ "a": 1 }), &json!({ "a": 1, "b": 2 })));
        assert!(!structural_equal(&json!([1, 2]), &json!([1, 2, 3])));
        assert!(structural_equal(&json!(null), &json!(null)));
        assert!(!structural_equal(&json!(1), &json!("1")));
    }
}
