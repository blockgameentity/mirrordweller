//! Avatar performance ranks and their limits, ported 1:1 from
//! `src/shared/constants/avatarPerformance.ts`.
//!
//! The tables are VRChat's official rank maximums: a stat is `Excellent` up to
//! its first bound, `Good` to the second, `Medium` to the third and `Poor` to
//! the fourth, and anything past that is `VeryPoor`. The displayed denominator
//! is `Poor`'s maximum, not an upload limit.

/// `PERFORMANCE_RANKS`, worst last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Excellent,
    Good,
    Medium,
    Poor,
    VeryPoor,
}

impl Rank {
    /// Every rank, in the array's order.
    pub const ALL: [Self; 5] = [
        Self::Excellent,
        Self::Good,
        Self::Medium,
        Self::Poor,
        Self::VeryPoor,
    ];

    /// The rank's VRChat name, which is what the API sends.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Excellent => "Excellent",
            Self::Good => "Good",
            Self::Medium => "Medium",
            Self::Poor => "Poor",
            Self::VeryPoor => "VeryPoor",
        }
    }

    /// `parsePerformanceRank`: the rank a stat string names, if any.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rank| rank.name() == value)
    }

    /// The rank's localisation key, as `PerformanceRank` labels it.
    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Excellent => "view.avatar.performance.rank.excellent",
            Self::Good => "view.avatar.performance.rank.good",
            Self::Medium => "view.avatar.performance.rank.medium",
            Self::Poor => "view.avatar.performance.rank.poor",
            Self::VeryPoor => "view.avatar.performance.rank.very_poor",
        }
    }

    /// The index into a limit table's four bounds, for this rank.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Excellent => 0,
            Self::Good => 1,
            Self::Medium => 2,
            Self::Poor => 3,
            Self::VeryPoor => 4,
        }
    }
}

/// `PerformancePlatform`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Pc,
    Android,
    Ios,
}

/// One stat's four rank maximums.
pub type Limits = [f64; 4];

/// `PC_PERFORMANCE_LIMITS`, by stat key.
pub const PC_PERFORMANCE_LIMITS: &[(&str, Limits)] = &[
    ("totalPolygons", [32000.0, 70000.0, 70000.0, 70000.0]),
    ("totalTextureUsage", [40.0, 75.0, 110.0, 150.0]),
    ("skinnedMeshCount", [1.0, 2.0, 8.0, 16.0]),
    ("meshCount", [4.0, 8.0, 16.0, 24.0]),
    ("materialSlotsUsed", [4.0, 8.0, 16.0, 32.0]),
    ("physBoneComponentCount", [4.0, 8.0, 16.0, 32.0]),
    ("physBoneTransformCount", [16.0, 64.0, 128.0, 256.0]),
    ("physBoneColliderCount", [4.0, 8.0, 16.0, 32.0]),
    ("physBoneCollisionCheckCount", [32.0, 128.0, 256.0, 512.0]),
    ("contactCount", [8.0, 16.0, 24.0, 32.0]),
    ("constraintCount", [100.0, 250.0, 300.0, 350.0]),
    ("constraintDepth", [20.0, 50.0, 80.0, 100.0]),
    ("animatorCount", [1.0, 4.0, 16.0, 32.0]),
    ("boneCount", [75.0, 150.0, 256.0, 400.0]),
    ("lightCount", [0.0, 0.0, 0.0, 1.0]),
    ("particleSystemCount", [0.0, 4.0, 8.0, 16.0]),
    ("totalMaxParticles", [0.0, 300.0, 1000.0, 2500.0]),
    ("meshParticleMaxPolygons", [0.0, 1000.0, 2000.0, 5000.0]),
    ("particleTrailsEnabled", [0.0, 0.0, 1.0, 1.0]),
    ("particleCollisionEnabled", [0.0, 0.0, 1.0, 1.0]),
    ("trailRendererCount", [1.0, 2.0, 4.0, 8.0]),
    ("lineRendererCount", [1.0, 2.0, 4.0, 8.0]),
    ("raycastCount", [1.0, 4.0, 8.0, 15.0]),
    ("clothCount", [0.0, 1.0, 1.0, 1.0]),
    ("totalClothVertices", [0.0, 50.0, 100.0, 200.0]),
    ("physicsColliders", [0.0, 1.0, 8.0, 8.0]),
    ("physicsRigidbodies", [0.0, 1.0, 8.0, 8.0]),
    ("audioSourceCount", [1.0, 4.0, 8.0, 8.0]),
];

/// `MOBILE_PERFORMANCE_LIMITS`, by stat key.
pub const MOBILE_PERFORMANCE_LIMITS: &[(&str, Limits)] = &[
    ("totalPolygons", [7500.0, 10000.0, 15000.0, 20000.0]),
    ("totalTextureUsage", [10.0, 18.0, 25.0, 40.0]),
    ("skinnedMeshCount", [1.0, 1.0, 2.0, 2.0]),
    ("meshCount", [1.0, 1.0, 2.0, 2.0]),
    ("materialSlotsUsed", [1.0, 1.0, 2.0, 4.0]),
    ("animatorCount", [1.0, 1.0, 1.0, 2.0]),
    ("boneCount", [75.0, 90.0, 150.0, 150.0]),
    ("physBoneComponentCount", [0.0, 4.0, 6.0, 8.0]),
    ("physBoneTransformCount", [0.0, 16.0, 32.0, 64.0]),
    ("physBoneColliderCount", [0.0, 4.0, 8.0, 16.0]),
    ("physBoneCollisionCheckCount", [0.0, 16.0, 32.0, 64.0]),
    ("contactCount", [2.0, 4.0, 8.0, 16.0]),
    ("constraintCount", [30.0, 60.0, 120.0, 150.0]),
    ("constraintDepth", [5.0, 15.0, 35.0, 50.0]),
    ("particleSystemCount", [0.0, 0.0, 0.0, 2.0]),
    ("totalMaxParticles", [0.0, 0.0, 0.0, 200.0]),
    ("meshParticleMaxPolygons", [0.0, 0.0, 0.0, 400.0]),
    ("particleTrailsEnabled", [0.0, 0.0, 0.0, 1.0]),
    ("particleCollisionEnabled", [0.0, 0.0, 0.0, 1.0]),
    ("trailRendererCount", [0.0, 0.0, 0.0, 1.0]),
    ("lineRendererCount", [0.0, 0.0, 0.0, 1.0]),
    ("raycastCount", [1.0, 2.0, 4.0, 8.0]),
];

/// `MOBILE_REMOVED_STATS`: the stats a mobile upload drops.
pub const MOBILE_REMOVED_STATS: &[&str] = &[
    "lightCount",
    "clothCount",
    "totalClothVertices",
    "physicsColliders",
    "physicsRigidbodies",
    "audioSourceCount",
];

/// `PERFORMANCE_BOUNDS_LIMITS`: the three hinted bounds, per detail level.
pub const PERFORMANCE_BOUNDS_LIMITS: [[f64; 3]; 4] = [
    [2.5, 2.5, 2.5],
    [4.0, 4.0, 4.0],
    [5.0, 6.0, 5.0],
    [5.0, 6.0, 5.0],
];

/// `PERFORMANCE_TEXTURE_BYTES_PER_MIB`.
pub const PERFORMANCE_TEXTURE_BYTES_PER_MIB: f64 = 1_048_576.0;

/// The limit table for a platform: `MOBILE_PERFORMANCE_LIMITS` for either
/// mobile platform, `PC_PERFORMANCE_LIMITS` otherwise.
#[must_use]
pub fn limits_for(platform: Platform) -> &'static [(&'static str, Limits)] {
    match platform {
        Platform::Pc => PC_PERFORMANCE_LIMITS,
        Platform::Android | Platform::Ios => MOBILE_PERFORMANCE_LIMITS,
    }
}

/// Whether a stat is dropped from the mobile tables.
#[must_use]
pub fn is_removed_on_mobile(stat: &str) -> bool {
    MOBILE_REMOVED_STATS.contains(&stat)
}

/// The rank a stat value falls in for `platform`. A stat with no limit for the
/// platform ranks `Excellent`, as an absent bound imposes nothing.
#[must_use]
pub fn rank_of(platform: Platform, stat: &str, value: f64) -> Rank {
    let Some((_, limits)) = limits_for(platform).iter().find(|(key, _)| *key == stat) else {
        return Rank::Excellent;
    };
    for (index, bound) in limits.iter().enumerate() {
        if value <= *bound {
            return Rank::ALL[index];
        }
    }
    Rank::VeryPoor
}

/// The displayed denominator for a stat: `Poor`'s maximum, which is the last
/// bound in the table.
#[must_use]
pub fn denominator(platform: Platform, stat: &str) -> Option<f64> {
    limits_for(platform)
        .iter()
        .find(|(key, _)| *key == stat)
        .map(|(_, limits)| limits[3])
}

#[cfg(test)]
#[path = "avatarperformance_tests.rs"]
mod tests;

