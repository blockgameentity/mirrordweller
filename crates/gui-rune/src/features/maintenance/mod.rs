//! The maintenance feature.

use super::Feature;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {}

pub static FEATURE: Feature = Feature { ..Feature::named("maintenance") };
