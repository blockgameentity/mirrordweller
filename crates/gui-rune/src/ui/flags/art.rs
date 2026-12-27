//! The pictures, from flag-icons (LICENSES/flag-icons-MIT.txt). Esperanto and Toki Pona
//! belong to no country, so theirs are drawn here.

use rune::Icon;

macro_rules! flags {
    ($($code:literal)*) => {
        /// Every flag by its code, which is also what `ui.country.<code>` is named after.
        pub static FLAGS: &[(&str, Icon)] = &[
            $(($code, Icon::svg(concat!("Flag-", $code), include_str!(concat!("../../../assets/flags/", $code, ".svg")))),)*
        ];
    };
}

flags! {
    "am" "au" "bd" "bg" "cn" "cz" "de" "dk" "ee" "eo" "es" "eu" "fi" "fr" "gb-sct" "gb"
    "gb-wls" "gr" "hk" "hr" "hu" "id" "ie" "il" "in" "is" "it" "jp" "kr" "lt" "lu" "lv" "mk"
    "mt" "my" "nl" "no" "nz" "ph" "pl" "pt" "ro" "ru" "sa" "se" "si" "sk" "th" "tok" "tr"
    "tw" "ua" "us" "vn" "za"
}
