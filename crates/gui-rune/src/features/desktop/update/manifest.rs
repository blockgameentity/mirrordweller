//! The `latest_*.json` release asset the Tauri updater read.

use std::collections::HashMap;

use serde::Deserialize;
use vrcx_0_application_core::{UpdaterCheckRequest, UpdaterMetadata};

use super::version::Version;

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    #[serde(default)]
    pub platforms: HashMap<String, Platform>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Platform {
    pub url: String,
    pub signature: String,
}

/// An update this build may install.
#[derive(Debug, Clone)]
pub struct Release {
    pub metadata: UpdaterMetadata,
    pub asset: Platform,
}

/// Refuses a request that must not be made at all.
pub fn allowed(request: &UpdaterCheckRequest) -> Result<(), String> {
    let current = Version::parse(&request.current_version)
        .ok_or_else(|| format!("Invalid current update version: {}", request.current_version))?;
    let expected = Version::parse(&request.expected_version)
        .ok_or_else(|| format!("Invalid expected update version: {}", request.expected_version))?;
    if !request.allow_downgrades && expected <= current {
        return Err("Expected update version must be newer than the current version.".into());
    }
    Ok(())
}

/// The release the manifest offers, if it is the one that was asked for.
pub fn release(json: &str, request: &UpdaterCheckRequest) -> Result<Option<Release>, String> {
    let manifest: Manifest = serde_json::from_str(json)
        .map_err(|error| format!("Failed to check for updates: {error}"))?;
    let offered = manifest.version.trim_start_matches('v');
    if Version::parse(offered) != Version::parse(&request.expected_version) {
        return Ok(None);
    }
    let asset = manifest.platforms.get(&request.target).ok_or_else(|| {
        format!(
            "Failed to check for updates: the manifest has no {} build.",
            request.target
        )
    })?;
    Ok(Some(Release {
        metadata: UpdaterMetadata {
            current_version: request.current_version.clone(),
            version: offered.to_string(),
            date: manifest.pub_date,
            body: manifest.notes,
        },
        asset: asset.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(current: &str, expected: &str, allow_downgrades: bool) -> UpdaterCheckRequest {
        UpdaterCheckRequest {
            target: "linux-x86_64-deb-stable".into(),
            current_version: current.into(),
            expected_version: expected.into(),
            allow_downgrades,
            ..Default::default()
        }
    }

    const JSON: &str = r#"{"version":"2.0.0","notes":"n",
        "platforms":{"linux-x86_64-deb-stable":{"url":"https://x/y.deb","signature":"s"}}}"#;

    #[test]
    fn only_newer_versions_unless_downgrades_are_allowed() {
        assert!(allowed(&request("1.0.0", "2.0.0", false)).is_ok());
        assert!(allowed(&request("2.0.0", "2.0.0", false)).is_err());
        assert!(allowed(&request("2.0.0", "1.0.0", false)).is_err());
        assert!(allowed(&request("2.0.0", "1.0.0", true)).is_ok());
    }

    #[test]
    fn takes_only_the_expected_version_for_this_target() {
        let found = release(JSON, &request("1.0.0", "2.0.0", false)).unwrap().unwrap();
        assert_eq!(found.asset.url, "https://x/y.deb");
        assert!(release(JSON, &request("1.0.0", "3.0.0", false)).unwrap().is_none());
        let mut other = request("1.0.0", "2.0.0", false);
        other.target = "windows-x86_64-stable".into();
        assert!(release(JSON, &other).is_err());
    }
}
