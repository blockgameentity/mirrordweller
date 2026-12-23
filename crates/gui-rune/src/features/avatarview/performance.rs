//! VRChat's file analysis per platform, and each figure's rank.

use serde_json::Value;

use super::model::field;
use crate::avatarperformance::{
    PERFORMANCE_BOUNDS_LIMITS, PERFORMANCE_TEXTURE_BYTES_PER_MIB, Platform, Rank, denominator,
    is_removed_on_mobile, limits_for, rank_of,
};
use crate::features::avatars::answer;
use crate::state::State;

pub const PLATFORMS: [(Platform, &str, &str); 3] = [
    (Platform::Pc, "standalonewindows", "PC"),
    (Platform::Android, "android", "Android"),
    (Platform::Ios, "ios", "iOS"),
];

pub const GROUPS: [(&str, &[(&str, &str)]); 3] = [
    (
        "geometry",
        &[
            ("bounds", "bounds"),
            ("skinnedMeshCount", "skinned_meshes"),
            ("meshCount", "basic_meshes"),
            ("materialSlotsUsed", "material_slots"),
            ("boneCount", "bones"),
            ("totalVertices", "vertices"),
            ("blendShapeCount", "blend_shapes"),
        ],
    ),
    (
        "dynamics",
        &[
            ("physBoneComponentCount", "physbone_components"),
            ("physBoneTransformCount", "affected_transforms"),
            ("physBoneColliderCount", "physbone_colliders"),
            ("physBoneCollisionCheckCount", "collision_checks"),
            ("contactCount", "contacts"),
            ("constraintCount", "constraints"),
            ("constraintDepth", "constraint_depth"),
        ],
    ),
    (
        "components",
        &[
            ("animatorCount", "animators"),
            ("particleSystemCount", "particle_systems"),
            ("totalMaxParticles", "max_particles"),
            ("meshParticleMaxPolygons", "mesh_particle_triangles"),
            ("lightCount", "lights"),
            ("audioSourceCount", "audio_sources"),
            ("raycastCount", "raycasts"),
            ("clothCount", "cloths"),
            ("totalClothVertices", "cloth_vertices"),
            ("trailRendererCount", "trail_renderers"),
            ("lineRendererCount", "line_renderers"),
            ("physicsColliders", "physics_colliders"),
            ("physicsRigidbodies", "rigidbodies"),
            ("particleTrailsEnabled", "particle_trails"),
            ("particleCollisionEnabled", "particle_collision"),
        ],
    ),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Analysis {
    #[default]
    Loading,
    /// VRChat has not finished analysing the file.
    Pending,
    Failed,
    Ready(Value),
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub platforms: Vec<(Platform, Analysis)>,
    /// The platform picked on the tab.
    pub picked: Option<Platform>,
}

impl Stats {
    pub fn get(&self, platform: Platform) -> Option<&Analysis> {
        self.platforms
            .iter()
            .find(|(it, _)| *it == platform)
            .map(|(_, analysis)| analysis)
    }

    /// The tab is only offered when it will have something to say.
    pub fn worth_showing(&self) -> bool {
        self.platforms.iter().any(|(_, analysis)| match analysis {
            Analysis::Loading | Analysis::Pending => true,
            Analysis::Ready(json) => json.get("avatarStats").is_some() || has_size(json),
            Analysis::Failed => false,
        })
    }

    /// The platform on show: the picked one, else the first there is.
    pub fn current(&self) -> Option<(Platform, &Analysis)> {
        self.picked
            .and_then(|picked| self.get(picked).map(|analysis| (picked, analysis)))
            .or_else(|| self.platforms.first().map(|(it, analysis)| (*it, analysis)))
    }
}

fn has_size(json: &Value) -> bool {
    json.get("fileSize").and_then(Value::as_f64).is_some()
}

pub fn megabytes(json: &Value, key: &str) -> Option<String> {
    let bytes = json.get(key).and_then(Value::as_f64)?;
    Some(format!("{:.2} MB", bytes / PERFORMANCE_TEXTURE_BYTES_PER_MIB))
}

/// One figure as the tab draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub value: String,
    pub limit: Option<String>,
    pub rank: Option<Rank>,
    /// How much of the `Poor` limit is used.
    pub ratio: Option<f32>,
}

fn number(value: f64) -> String {
    if value.fract() != 0.0 {
        return format!("{value:.2}");
    }
    let digits = format!("{value:.0}");
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn bounds(value: &Value) -> Option<Stat> {
    let axes: Vec<f64> = value.as_array()?.iter().filter_map(Value::as_f64).collect();
    if axes.len() != 3 || axes.iter().any(|axis| *axis < 0.0) {
        return None;
    }
    let index = PERFORMANCE_BOUNDS_LIMITS
        .iter()
        .position(|limit| axes.iter().zip(limit).all(|(axis, max)| axis <= max))
        .unwrap_or(4);
    let max = PERFORMANCE_BOUNDS_LIMITS[3];
    let ratio = axes.iter().zip(max).map(|(a, m)| a / m).fold(0.0, f64::max);
    let join = |axes: &[f64]| {
        axes.iter()
            .map(|axis| format!("{axis:.2}"))
            .collect::<Vec<_>>()
            .join("×")
    };
    Some(Stat {
        value: format!("{} m", join(&axes)),
        limit: Some(format!("{} m", join(&max))),
        rank: Some(Rank::ALL[index]),
        ratio: Some(ratio as f32),
    })
}

/// `None` when the figure is missing or VRChat dropped it on mobile. A missing
/// figure must not look like zero.
pub fn assess(platform: Platform, key: &str, stats: &Value) -> Option<Stat> {
    if platform != Platform::Pc && is_removed_on_mobile(key) {
        return None;
    }
    let value = stats.get(key)?;
    if key == "bounds" {
        return bounds(value);
    }
    let ranked = limits_for(platform).iter().any(|(it, _)| *it == key);
    if let Some(on) = value.as_bool() {
        let word = |on: bool| {
            if on {
                crate::i18n::display("dialog.avatar.performance.yes")
            } else {
                crate::i18n::display("dialog.avatar.performance.no")
            }
        };
        let numeric = f64::from(u8::from(on));
        let limit = denominator(platform, key);
        return Some(Stat {
            value: word(on),
            limit: limit.map(|max| word(max > 0.0)),
            rank: ranked.then(|| rank_of(platform, key, numeric)),
            ratio: None,
        });
    }
    let raw = value.as_f64().filter(|it| *it >= 0.0)?;
    let numeric = if key == "totalTextureUsage" {
        raw / PERFORMANCE_TEXTURE_BYTES_PER_MIB
    } else {
        raw
    };
    let limit = denominator(platform, key);
    Some(Stat {
        value: number(numeric),
        limit: limit.map(number),
        rank: ranked.then(|| rank_of(platform, key, numeric)),
        ratio: limit.map(|max| {
            if max > 0.0 {
                (numeric / max) as f32
            } else if numeric > 0.0 {
                1.0
            } else {
                0.0
            }
        }),
    })
}

/// Asks for the analysis of each platform's download.
pub fn load(s: &mut State) {
    let view = &s.features.avatarview;
    let generation = view.generation;
    let Some(avatar) = &view.avatar else {
        return;
    };
    let wanted: Vec<_> = PLATFORMS
        .iter()
        .filter_map(|(platform, name, _)| {
            Some((*platform, avatar.package(name, &view.local.sdk)?))
        })
        .collect();
    let picked = view.performance.picked;
    s.features.avatarview.performance = Stats {
        platforms: wanted.iter().map(|(it, _)| (*it, Analysis::Loading)).collect(),
        picked,
    };
    for (platform, package) in wanted {
        s.backend.call(
            "app__vrchat_file_analysis_get",
            move |host| async move {
                host.vrchat_remote()
                    .file_analysis(package.file_id, i64::from(package.version), package.variant)
                    .await
            },
            move |s, result, _| {
                if !s.features.avatarview.is(generation) {
                    return;
                }
                let analysis = match result {
                    Ok(response) if response.status == 202 => Analysis::Pending,
                    Ok(response) => match answer(response.status, &response.data) {
                        Ok(json) if field(&json, "status") == "pending" => Analysis::Pending,
                        Ok(json) => Analysis::Ready(json),
                        Err(_) => Analysis::Failed,
                    },
                    Err(_) => Analysis::Failed,
                };
                if let Some(slot) = s
                    .features
                    .avatarview
                    .performance
                    .platforms
                    .iter_mut()
                    .find(|(it, _)| *it == platform)
                {
                    slot.1 = analysis;
                }
            },
        );
    }
}
