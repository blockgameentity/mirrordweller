use super::*;

#[path = "settingsentries1a.rs"]
mod settingsentries1a;
pub(crate) use settingsentries1a::PART as SETTINGSENTRIES1A;
#[path = "settingsentries1b.rs"]
mod settingsentries1b;
pub(crate) use settingsentries1b::PART as SETTINGSENTRIES1B;
#[path = "settingsentries2a.rs"]
mod settingsentries2a;
pub(crate) use settingsentries2a::PART as SETTINGSENTRIES2A;
#[path = "settingsentries2b.rs"]
mod settingsentries2b;
pub(crate) use settingsentries2b::PART as SETTINGSENTRIES2B;
#[path = "settingsentries3a.rs"]
mod settingsentries3a;
pub(crate) use settingsentries3a::PART as SETTINGSENTRIES3A;
#[path = "settingsentries3b.rs"]
mod settingsentries3b;
pub(crate) use settingsentries3b::PART as SETTINGSENTRIES3B;
#[path = "settingsentries4a.rs"]
mod settingsentries4a;
pub(crate) use settingsentries4a::PART as SETTINGSENTRIES4A;
#[path = "settingsentries4b.rs"]
mod settingsentries4b;
pub(crate) use settingsentries4b::PART as SETTINGSENTRIES4B;

/// The eight declarations, in card then declaration order.
static PARTS: [&[Entry]; 8] = [
    &SETTINGSENTRIES1A,
    &SETTINGSENTRIES1B,
    &SETTINGSENTRIES2A,
    &SETTINGSENTRIES2B,
    &SETTINGSENTRIES3A,
    &SETTINGSENTRIES3B,
    &SETTINGSENTRIES4A,
    &SETTINGSENTRIES4B,
];

/// `SETTINGS_MANIFEST`: every setting, in card then declaration order.
pub fn entries() -> impl Iterator<Item = &'static Entry> {
    PARTS.iter().copied().flatten()
}
