//! `src/lib/densityPreset.ts`: the density picker's sanitise-then-look-up
//! helper.

/// A density preset: a default key and the configs stored per key.
#[derive(Debug, Clone, Copy)]
pub struct DensityPreset<'a, T> {
    pub default_key: &'a str,
    /// The presets, in the order the source declares them.
    pub configs: &'a [(&'a str, T)],
}

impl<'a, T: Copy> DensityPreset<'a, T> {
    /// `sanitize`: a trimmed key that names a preset, else the default. A
    /// non-string or unknown value takes the default, never `None`.
    #[must_use]
    pub fn sanitize(&self, value: Option<&str>) -> &'a str {
        let normalized = value.unwrap_or("").trim();
        if self.configs.iter().any(|(key, _)| *key == normalized) {
            self
                .configs
                .iter()
                .find(|(key, _)| *key == normalized)
                .map_or(self.default_key, |(key, _)| *key)
        } else {
            self.default_key
        }
    }

    /// `getConfig`: the preset the value sanitises to.
    #[must_use]
    pub fn config(&self, value: Option<&str>) -> T {
        let key = self.sanitize(value);
        self
            .configs
            .iter()
            .find(|(candidate, _)| *candidate == key)
            .map_or_else(
                || {
                    // The default key is always one of the presets, so its
                    // config exists; a preset that disagrees falls back to the
                    // first one rather than panicking.
                    self.configs
                        .first()
                        .map(|(_, config)| *config)
                        .expect("a density preset declares at least one config")
                },
                |(_, config)| *config,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIGS: &[(&str, f32)] = &[
        ("compact", 20.0),
        ("standard", 28.0),
        ("comfortable", 36.0),
    ];

    fn preset() -> DensityPreset<'static, f32> {
        DensityPreset {
            default_key: "standard",
            configs: CONFIGS,
        }
    }

    #[test]
    fn a_known_key_is_kept_and_trimmed() {
        assert_eq!(preset().sanitize(Some("compact")), "compact");
        assert_eq!(preset().sanitize(Some("  compact  ")), "compact");
        assert_eq!(preset().config(Some("comfortable")), 36.0);
    }

    #[test]
    fn an_unknown_empty_or_missing_value_takes_the_default() {
        assert_eq!(preset().sanitize(None), "standard");
        assert_eq!(preset().sanitize(Some("")), "standard");
        assert_eq!(preset().sanitize(Some("   ")), "standard");
        assert_eq!(preset().sanitize(Some("dense")), "standard");
        assert_eq!(preset().sanitize(Some("Compact")), "standard");
        assert_eq!(preset().config(None), 28.0);
    }
}

