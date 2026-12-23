//! The avatar as VRChat sent it.

use serde_json::Value;

use crate::features::avatars::Row;
use crate::fileutils::{
    extract_file_id, extract_file_version, extract_variant_version, replace_vrchat_package_url,
};

#[derive(Debug, Clone)]
pub struct Avatar {
    pub row: Row,
    pub raw: Value,
}

/// What VRChat's cache and file analysis file a package under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub file_id: String,
    pub version: i32,
    pub variant: String,
    pub variant_version: i32,
}

/// One marketplace listing that sells the avatar.
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub description: String,
    pub image: String,
    pub price: i64,
    pub plus_price: Option<i64>,
    pub duration: Option<(i64, String)>,
    pub kind: String,
}

pub fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn unity(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.chars().take_while(char::is_ascii_digit).collect::<String>())
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// A package without a version, or an unknown SDK version, rules nothing out.
fn compatible(package: &Value, sdk: &str) -> bool {
    let version = field(package, "unityVersion");
    sdk.is_empty() || version.is_empty() || unity(version) <= unity(sdk)
}

fn parse_package(url: &str, variant: &str) -> Option<Package> {
    let file_id = extract_file_id(url);
    let version = extract_file_version(url).parse().ok()?;
    let variant = match variant {
        "" | "standard" | "none" => "security",
        other => other,
    };
    let variant_version = extract_variant_version(url).parse().unwrap_or(0);
    (!file_id.is_empty()).then(|| Package {
        file_id,
        version,
        variant: variant.to_owned(),
        variant_version,
    })
}

impl Avatar {
    pub fn parse(raw: Value) -> Option<Self> {
        Some(Self {
            row: Row::parse(&raw, false)?,
            raw,
        })
    }

    /// VRChat answered a change: take what it sent, keep the rest.
    pub fn merge(&mut self, next: &Value) {
        if field(next, "id") != self.row.id {
            return;
        }
        self.row.merge(next);
        if let (Some(raw), Some(next)) = (self.raw.as_object_mut(), next.as_object()) {
            for (key, value) in next {
                raw.insert(key.clone(), value.clone());
            }
        }
    }

    pub fn packages(&self) -> &[Value] {
        self.raw
            .get("unityPackages")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// The impostorizer version, when there is an impostor.
    pub fn impostor(&self) -> Option<&str> {
        self.packages()
            .iter()
            .find(|package| field(package, "variant") == "impostor")
            .map(|package| field(package, "impostorizerVersion"))
    }

    /// Whether VRChat can fall back to it on Quest or iOS.
    pub fn has_mobile(&self) -> bool {
        self.packages()
            .iter()
            .any(|package| matches!(field(package, "platform"), "android" | "ios"))
    }

    pub fn is_fallback(&self) -> bool {
        self.row
            .vrc_tags
            .iter()
            .any(|tag| tag.to_lowercase().contains("quest"))
    }

    pub fn is_marketplace(&self) -> bool {
        !field(&self.raw, "productId").is_empty()
    }

    fn package_url(&self) -> &str {
        let direct = field(&self.raw, "unityPackageUrl");
        if !direct.is_empty() {
            return direct;
        }
        self.raw.get("unityPackage").map_or("", |it| field(it, "url"))
    }

    /// Where the `.vrca` can be downloaded from, if VRChat said.
    pub fn download_url(&self) -> Option<String> {
        let url = self.package_url();
        (!url.is_empty())
            .then(|| replace_vrchat_package_url(Some(url)))
            .filter(|url| !url.is_empty())
    }

    pub fn has_future_proofing(&self) -> bool {
        !field(&self.raw, "unityPackageUrl").is_empty()
    }

    /// The package of `platform` that VRChat would load with `sdk`.
    pub fn package(&self, platform: &str, sdk: &str) -> Option<Package> {
        self.packages()
            .iter()
            .rev()
            .filter(|package| field(package, "platform") == platform && compatible(package, sdk))
            .filter(|package| matches!(field(package, "variant"), "" | "none" | "standard" | "security"))
            .find_map(|package| parse_package(field(package, "assetUrl"), field(package, "variant")))
    }

    /// The download this computer would have cached.
    pub fn cache_package(&self, sdk: &str) -> Option<Package> {
        self.package("standalonewindows", sdk)
            .or_else(|| self.package("standalonewindows", ""))
            .or_else(|| parse_package(field(&self.raw, "assetUrl"), ""))
    }

    pub fn listings(&self) -> Vec<Listing> {
        let found = ["publishedListings", "listings"]
            .into_iter()
            .find_map(|key| self.raw.get(key).and_then(Value::as_array));
        found
            .into_iter()
            .flatten()
            .map(|it| {
                let id = [field(it, "listingId"), field(it, "id")]
                    .into_iter()
                    .find(|id| !id.is_empty())
                    .unwrap_or_default();
                let name = field(it, "displayName");
                let image = match (field(it, "imageUrl"), field(it, "imageId")) {
                    ("", "") => String::new(),
                    ("", file) => format!("https://api.vrchat.cloud/api/1/file/{file}/1"),
                    (url, _) => url.to_owned(),
                };
                let duration = it
                    .get("duration")
                    .and_then(Value::as_i64)
                    .filter(|n| *n > 0)
                    .map(|n| (n, field(it, "durationType").to_owned()))
                    .filter(|(_, unit)| !unit.is_empty());
                Listing {
                    id: id.to_owned(),
                    name: if name.is_empty() { id } else { name }.to_owned(),
                    description: field(it, "description").to_owned(),
                    image,
                    price: it.get("priceTokens").and_then(Value::as_i64).unwrap_or(0),
                    plus_price: it.get("vrcPlusDiscountPrice").and_then(Value::as_i64),
                    duration,
                    kind: field(it, "listingType").to_owned(),
                }
            })
            .collect()
    }
}
