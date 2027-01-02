use vrcx_0_i18n::resolve_locale;

const EN_LOCALE: &str = "en";

/// The languages notifications and overlays are written in: every language of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayLocale {
    #[default]
    En,
    Cs,
    De,
    Es,
    Fr,
    Ja,
    Ko,
    Pt,
    Ru,
    ZhCn,
    ZhTw,
}

impl OverlayLocale {
    pub(super) const ALL: [Self; 11] = [
        Self::En,
        Self::Cs,
        Self::De,
        Self::Es,
        Self::Fr,
        Self::Ja,
        Self::Ko,
        Self::Pt,
        Self::Ru,
        Self::ZhCn,
        Self::ZhTw,
    ];

    pub fn from_config(value: &str) -> Self {
        let code = resolve_locale(value, Self::ALL.map(Self::as_str), EN_LOCALE);
        Self::ALL
            .into_iter()
            .find(|locale| locale.as_str() == code)
            .unwrap_or_default()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => EN_LOCALE,
            Self::Cs => "cs",
            Self::De => "de",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Pt => "pt",
            Self::Ru => "ru",
            Self::ZhCn => "zh-CN",
            Self::ZhTw => "zh-TW",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_locale_uses_shared_language_normalization() {
        assert_eq!(OverlayLocale::from_config("zh-Hant"), OverlayLocale::ZhTw);
        assert_eq!(OverlayLocale::from_config("zh_HK"), OverlayLocale::ZhTw);
        assert_eq!(OverlayLocale::from_config("zh-MO"), OverlayLocale::ZhTw);
        assert_eq!(OverlayLocale::from_config("zh-Hans"), OverlayLocale::ZhCn);
        assert_eq!(OverlayLocale::from_config("ja-JP"), OverlayLocale::Ja);
        assert_eq!(OverlayLocale::from_config("ko-KR"), OverlayLocale::Ko);
        assert_eq!(OverlayLocale::from_config("de-DE"), OverlayLocale::De);
        assert_eq!(OverlayLocale::from_config("nl"), OverlayLocale::En);
    }

    #[test]
    fn every_locale_is_found_again_by_its_code() {
        for (index, locale) in OverlayLocale::ALL.into_iter().enumerate() {
            assert_eq!(locale as usize, index);
            assert_eq!(OverlayLocale::from_config(locale.as_str()), locale);
        }
    }
}
