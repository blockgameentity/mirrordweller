//! Mirrordweller's own mark, without the app icon's tile, in whatever colour it is given.

use rune::Icon;

pub static MARK: Icon = Icon::svg("Mirrordweller", include_str!("../../assets/icons/mark.svg"));
