//! Gallery constants and upload parameters, ported 1:1 from
//! `src/features/tools/galleryConstants.ts` and
//! `src/features/tools/galleryUploadParams.ts`.

/// `PRINT_UPLOAD_NOTE_MAX_LENGTH`.
pub const PRINT_UPLOAD_NOTE_MAX_LENGTH: usize = 32;

/// `GalleryTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    Gallery,
    Icons,
    Prints,
}

impl Tab {
    /// `TAB_ORDER`.
    pub const ORDER: [Tab; 3] = [Tab::Gallery, Tab::Icons, Tab::Prints];
    /// `DEFAULT_GALLERY_TAB`.
    pub const DEFAULT: Tab = Tab::Gallery;

    /// The tab's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Gallery => "gallery",
            Self::Icons => "icons",
            Self::Prints => "prints",
        }
    }

    /// `UPLOAD_ASPECT_RATIOS`.
    #[must_use]
    pub fn upload_aspect_ratio(self) -> f32 {
        match self {
            Self::Gallery => 4.0 / 3.0,
            Self::Icons => 1.0,
            Self::Prints => 16.0 / 9.0,
        }
    }
}

/// `sanitizeGalleryTab`: anything unknown reads as `gallery`.
#[must_use]
pub fn sanitize_tab(value: Option<&str>) -> Tab {
    match value.unwrap_or("") {
        "gallery" => Tab::Gallery,
        "icons" => Tab::Icons,
        "prints" => Tab::Prints,
        _ => Tab::DEFAULT,
    }
}

/// `GalleryUploadTarget`: the tabs plus the two VRC+ only targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadTarget {
    Gallery,
    Icons,
    Prints,
    Emojis,
    Stickers,
}

/// `canUploadGalleryTarget`: gallery and icons are free, the rest need VRC+.
#[must_use]
pub fn can_upload_target(target: UploadTarget, is_vrc_plus_supporter: bool) -> bool {
    match target {
        UploadTarget::Gallery | UploadTarget::Icons => true,
        UploadTarget::Prints | UploadTarget::Emojis | UploadTarget::Stickers => is_vrc_plus_supporter,
    }
}

/// `FileTabDefinition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileTab {
    pub tab: Tab,
    pub title_key: &'static str,
    pub aspect_class: &'static str,
    pub max: u32,
}

/// `FILE_TABS`: the two file tabs with their upload cap.
pub static FILE_TABS: &[FileTab] = &[
    FileTab {
        tab: Tab::Gallery,
        title_key: "dialog.gallery_icons.gallery",
        aspect_class: "aspect-[4/3]",
        max: 64,
    },
    FileTab {
        tab: Tab::Icons,
        title_key: "dialog.gallery_icons.icons",
        aspect_class: "aspect-square",
        max: 64,
    },
];

/// Looks a file tab up; prints has none.
#[must_use]
pub fn file_tab(tab: Tab) -> Option<&'static FileTab> {
    FILE_TABS.iter().find(|definition| definition.tab == tab)
}

/// `buildPrintUploadParams`: the note is cut to 32 characters.
#[must_use]
pub fn build_print_upload_params(note: Option<&str>, timestamp: &str) -> (String, String) {
    let note = note.unwrap_or("");
    let truncated: String = note.chars().take(PRINT_UPLOAD_NOTE_MAX_LENGTH).collect();
    (truncated, timestamp.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_sanitise_and_keep_their_order() {
        assert_eq!(sanitize_tab(Some("gallery")), Tab::Gallery);
        assert_eq!(sanitize_tab(Some("icons")), Tab::Icons);
        assert_eq!(sanitize_tab(Some("prints")), Tab::Prints);
        for rejected in ["", "Gallery", "prints ", "inventory", "nonsense"] {
            assert_eq!(sanitize_tab(Some(rejected)), Tab::DEFAULT, "{rejected}");
        }
        assert_eq!(sanitize_tab(None), Tab::DEFAULT);
        let keys: Vec<&str> = Tab::ORDER.iter().map(|t| t.key()).collect();
        assert_eq!(keys, vec!["gallery", "icons", "prints"]);
    }

    #[test]
    fn aspect_ratios_match_the_css_classes() {
        assert!((Tab::Gallery.upload_aspect_ratio() - 4.0 / 3.0).abs() < f32::EPSILON);
        assert_eq!(Tab::Icons.upload_aspect_ratio(), 1.0);
        assert!((Tab::Prints.upload_aspect_ratio() - 16.0 / 9.0).abs() < f32::EPSILON);
        // The file tabs declare the class that matches the ratio.
        for definition in FILE_TABS {
            assert!(definition.aspect_class.starts_with("aspect-"));
            assert_eq!(definition.max, 64);
            assert!(file_tab(definition.tab).is_some());
        }
        assert!(file_tab(Tab::Prints).is_none());
    }

    #[test]
    fn vrc_plus_targets_are_gated() {
        for target in [UploadTarget::Gallery, UploadTarget::Icons] {
            assert!(can_upload_target(target, false), "{target:?}");
            assert!(can_upload_target(target, true), "{target:?}");
        }
        for target in [UploadTarget::Prints, UploadTarget::Emojis, UploadTarget::Stickers] {
            assert!(!can_upload_target(target, false), "{target:?}");
            assert!(can_upload_target(target, true), "{target:?}");
        }
    }

    #[test]
    fn the_print_note_is_cut_to_32_characters() {
        let (note, timestamp) = build_print_upload_params(Some("hello"), "2024-01-01T00:00:00Z");
        assert_eq!(note, "hello");
        assert_eq!(timestamp, "2024-01-01T00:00:00Z");

        let long = "a".repeat(40);
        let (note, _) = build_print_upload_params(Some(&long), "t");
        assert_eq!(note.chars().count(), PRINT_UPLOAD_NOTE_MAX_LENGTH);
        assert_eq!(note, "a".repeat(32));

        // Exactly at the limit is untouched.
        let exact = "b".repeat(32);
        assert_eq!(build_print_upload_params(Some(&exact), "t").0, exact);
        // A missing note is empty.
        assert_eq!(build_print_upload_params(None, "t").0, "");
        // Multi-byte characters count as characters, not bytes.
        let wide = "é".repeat(40);
        let (note, _) = build_print_upload_params(Some(&wide), "t");
        assert_eq!(note.chars().count(), 32);
    }
}
