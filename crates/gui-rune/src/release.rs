//! What this build is: whether it may update itself, and the label of a test build.

/// Whether this build leaves updates alone. The published releases still hold
/// the old app, so only a build made with `VRCX_0_RUNE_UPDATES=1`, once Rune
/// releases exist, may offer and install them.
pub fn updates_off() -> bool {
    option_env!("VRCX_0_RUNE_UPDATES") != Some("1")
        || option_env!("VRCX_0_DISABLE_UPDATE_CHECK") == Some("1")
}

/// The label of a build that is not a release (`preview`, `test`, `devkit`),
/// shown beside the name.
#[must_use]
pub fn build_label() -> Option<&'static str> {
    option_env!("VRCX_0_BUILD_LABEL").map(str::trim).filter(|label| !label.is_empty())
}
