//! `src/shared/vrchatEndpoint.ts` and the file-URL helpers from
//! `src/shared/utils/entityMedia.ts`.

use std::sync::OnceLock;

use regex::Regex;

/// `DEFAULT_VRCHAT_API_ENDPOINT`.
pub const DEFAULT_VRCHAT_API_ENDPOINT: &str = "https://api.vrchat.cloud/api/1";

fn trimmed(endpoint: Option<&str>) -> String {
    endpoint.unwrap_or("").trim().to_owned()
}

/// `normalizeVrchatEndpoint`: the explicit endpoint, or the default.
#[must_use]
pub fn normalize_endpoint(endpoint: Option<&str>) -> String {
    let explicit = trimmed(endpoint);
    if explicit.is_empty() {
        DEFAULT_VRCHAT_API_ENDPOINT.to_owned()
    } else {
        explicit
    }
}

/// `normalizeVrchatEndpointDomain`: the endpoint with trailing slashes gone.
#[must_use]
pub fn normalize_endpoint_domain(endpoint: Option<&str>) -> String {
    normalize_endpoint(endpoint).trim_end_matches('/').to_owned()
}

/// `VRCHAT_IMAGE_FILE_PATTERN`, as an alternation of the two file-URL shapes.
fn image_file_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:file/(file_[a-f0-9-]+)/(\d+)(?:/file)?|image/(file_[a-f0-9-]+)/(\d+)/\d+)/?$",
        )
        .expect("a fixed pattern")
    })
}

/// `convertFileUrlToImageUrl`: rewrites a file URL into an image URL at
/// `resolution`, or returns the input untouched when it does not match.
#[must_use]
pub fn convert_file_url_to_image_url(
    url: Option<&str>,
    resolution: &str,
    endpoint_domain: Option<&str>,
) -> String {
    let Some(url) = url.filter(|url| !url.is_empty()) else {
        return String::new();
    };
    let Some(captures) = image_file_regex().captures(url) else {
        return url.to_owned();
    };
    let file_id = captures
        .get(1)
        .or_else(|| captures.get(3))
        .map_or("", |m| m.as_str());
    let version = captures
        .get(2)
        .or_else(|| captures.get(4))
        .map_or("", |m| m.as_str());
    format!(
        "{}/image/{file_id}/{version}/{resolution}",
        normalize_endpoint_domain(endpoint_domain)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_endpoint_falls_back_to_the_default_but_the_key_does_not() {
        assert_eq!(normalize_endpoint(None), DEFAULT_VRCHAT_API_ENDPOINT);
        assert_eq!(normalize_endpoint(Some("  ")), DEFAULT_VRCHAT_API_ENDPOINT);
        assert_eq!(
            normalize_endpoint_domain(Some("https://x/api/1///")),
            "https://x/api/1"
        );
    }

    #[test]
    fn both_file_url_shapes_rewrite_and_anything_else_passes_through() {
        let id = "file_0123456789abcdef-0123-4567-89ab-0123456789ab";
        assert_eq!(
            convert_file_url_to_image_url(
                Some(&format!("https://api.vrchat.cloud/api/1/file/{id}/7/file")),
                "128",
                None
            ),
            format!(
                "{DEFAULT_VRCHAT_API_ENDPOINT}/image/{id}/7/128"
            )
        );
        assert_eq!(
            convert_file_url_to_image_url(
                Some(&format!("https://api.vrchat.cloud/api/1/image/{id}/3/1")),
                "256",
                Some("https://cdn.example")
            ),
            format!("https://cdn.example/image/{id}/3/256")
        );
        assert_eq!(convert_file_url_to_image_url(Some("https://x/y.png"), "128", None), "https://x/y.png");
        assert_eq!(convert_file_url_to_image_url(None, "128", None), "");
        assert_eq!(convert_file_url_to_image_url(Some(""), "128", None), "");
    }

}
