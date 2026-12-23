//! Search page sizes, ported 1:1 from `src/features/search/searchPageSizes.ts`.

use serde_json::{Value, json};

/// `SEARCH_PAGE_SIZE_OPTIONS`.
pub const PAGE_SIZE_OPTIONS: [u32; 5] = [10, 20, 30, 40, 50];
/// `DEFAULT_SEARCH_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: u32 = 10;

/// `SearchActiveTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    User,
    World,
    Avatar,
    Group,
}

impl Tab {
    /// Every tab, in the order the app declares them.
    pub const ALL: [Tab; 4] = [Tab::User, Tab::World, Tab::Avatar, Tab::Group];

    /// The tab's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::World => "world",
            Self::Avatar => "avatar",
            Self::Group => "group",
        }
    }
}

/// `SearchPageSizes`: one page size per tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSizes {
    pub user: u32,
    pub world: u32,
    pub avatar: u32,
    pub group: u32,
}

impl Default for PageSizes {
    fn default() -> Self {
        Self {
            user: DEFAULT_PAGE_SIZE,
            world: DEFAULT_PAGE_SIZE,
            avatar: DEFAULT_PAGE_SIZE,
            group: DEFAULT_PAGE_SIZE,
        }
    }
}

impl PageSizes {
    /// The size for `tab`.
    #[must_use]
    pub fn get(self, tab: Tab) -> u32 {
        match tab {
            Tab::User => self.user,
            Tab::World => self.world,
            Tab::Avatar => self.avatar,
            Tab::Group => self.group,
        }
    }

    /// Sets the size for `tab`, sanitising it.
    pub fn set(&mut self, tab: Tab, value: u32) {
        let value = sanitize(value);
        match tab {
            Tab::User => self.user = value,
            Tab::World => self.world = value,
            Tab::Avatar => self.avatar = value,
            Tab::Group => self.group = value,
        }
    }

    /// The JSON shape the app stores.
    #[must_use]
    pub fn to_json(self) -> Value {
        json!({
            "user": self.user,
            "world": self.world,
            "avatar": self.avatar,
            "group": self.group,
        })
    }

    /// `readSearchPageSizes`: a stored value that isn't an object reads as the
    /// defaults, and each tab is sanitised on its own.
    #[must_use]
    pub fn from_stored(stored: Option<&Value>) -> Self {
        let Some(object) = stored.and_then(Value::as_object) else {
            return Self::default();
        };
        let mut sizes = Self::default();
        for tab in Tab::ALL {
            let value = object.get(tab.key()).and_then(Value::as_u64);
            if let Some(value) = value {
                sizes.set(tab, u32::try_from(value).unwrap_or(DEFAULT_PAGE_SIZE));
            }
        }
        sizes
    }
}

/// `sanitizePageSize`: only the offered options survive.
#[must_use]
pub fn sanitize(value: u32) -> u32 {
    if PAGE_SIZE_OPTIONS.contains(&value) {
        value
    } else {
        DEFAULT_PAGE_SIZE
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_offered_sizes_survive() {
        for option in PAGE_SIZE_OPTIONS {
            assert_eq!(sanitize(option), option);
        }
        for rejected in [0, 1, 9, 11, 15, 25, 49, 51, 1000, u32::MAX] {
            assert_eq!(sanitize(rejected), DEFAULT_PAGE_SIZE, "{rejected}");
        }
    }

    #[test]
    fn every_tab_defaults_to_ten() {
        let sizes = PageSizes::default();
        for tab in Tab::ALL {
            assert_eq!(sizes.get(tab), 10);
        }
    }

    #[test]
    fn setting_a_tab_sanitises_it() {
        let mut sizes = PageSizes::default();
        sizes.set(Tab::World, 50);
        assert_eq!(sizes.get(Tab::World), 50);
        sizes.set(Tab::World, 7);
        assert_eq!(sizes.get(Tab::World), DEFAULT_PAGE_SIZE);
        // Other tabs are untouched.
        assert_eq!(sizes.get(Tab::User), 10);
    }

    #[test]
    fn a_stored_object_is_read_per_tab() {
        let stored = json!({ "user": 20, "world": 999, "avatar": "nope" });
        let sizes = PageSizes::from_stored(Some(&stored));
        assert_eq!(sizes.user, 20);
        // An invalid value falls back, it does not error.
        assert_eq!(sizes.world, DEFAULT_PAGE_SIZE);
        // A wrong type counts as absent.
        assert_eq!(sizes.avatar, DEFAULT_PAGE_SIZE);
        // A missing key keeps the default.
        assert_eq!(sizes.group, DEFAULT_PAGE_SIZE);
    }

    #[test]
    fn non_object_and_missing_stored_values_read_as_defaults() {
        for stored in [None, Some(&json!("nope")), Some(&json!(42)), Some(&Value::Null), Some(&json!([1, 2]))] {
            assert_eq!(PageSizes::from_stored(stored), PageSizes::default());
        }
    }

    #[test]
    fn the_stored_shape_round_trips() {
        let mut sizes = PageSizes::default();
        sizes.set(Tab::User, 30);
        sizes.set(Tab::Group, 50);
        let json = sizes.to_json();
        assert_eq!(PageSizes::from_stored(Some(&json)), sizes);
        assert_eq!(json["user"], json!(30));
        assert_eq!(json["group"], json!(50));
        assert_eq!(json["world"], json!(10));
    }
}
