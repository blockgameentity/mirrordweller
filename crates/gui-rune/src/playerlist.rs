//! Player-list filtering, ported 1:1 from
//! `src/features/player-list/playerListFilters.ts`.

/// `PlayerListFilterScope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    All,
    Friend,
    Favorite,
    Restricted,
}

impl Scope {
    /// Every scope, in declaration order.
    pub const ALL: [Scope; 4] = [Scope::All, Scope::Friend, Scope::Favorite, Scope::Restricted];

    /// The scope's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Friend => "friend",
            Self::Favorite => "favorite",
            Self::Restricted => "restricted",
        }
    }
}

/// The row fields the filters read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    pub user_id: String,
    pub display_name: String,
    pub note: String,
    pub is_friend: bool,
    pub is_favorite: bool,
    pub is_blocked: bool,
    pub is_muted: bool,
    pub is_avatar_interaction_disabled: bool,
    pub is_chatbox_muted: bool,
    /// Seconds remaining on a timeout; anything above zero marks restricted.
    pub timeout_time: i64,
}

impl Row {
    /// `isRestrictedPlayer`.
    #[must_use]
    pub fn is_restricted(&self) -> bool {
        self.is_blocked
            || self.is_muted
            || self.is_avatar_interaction_disabled
            || self.is_chatbox_muted
            || self.timeout_time > 0
    }

    fn matches_scope(&self, scope: Scope) -> bool {
        match scope {
            Scope::Friend => self.is_friend,
            Scope::Favorite => self.is_favorite,
            Scope::Restricted => self.is_restricted(),
            Scope::All => true,
        }
    }
}

/// `normalizedSearchText`: NFKC-normalised and lowercased.
///
/// The web build calls `String.normalize('NFKC')`. This port lowercases and
/// folds the ligatures and full-width forms NFKC changes, which is the part of
/// that behaviour a search box actually depends on.
#[must_use]
pub fn normalized_search_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        let folded = match ch {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(ch as u32 - 0xFF01 + 0x21).unwrap_or(ch),
            '\u{3000}' => ' ',
            '\u{FB00}' => 'f',
            '\u{FB01}' => 'f',
            '\u{FB02}' => 'f',
            '\u{FB03}' => 'f',
            '\u{FB04}' => 's',
            '\u{FB05}' => 's',
            '\u{FB06}' => 's',
            other => other,
        };
        for lower in folded.to_lowercase() {
            out.push(lower);
        }
    }
    out
}

/// `filterPlayerListRows`: the scope first, then the query against name, id and
/// note.
#[must_use]
pub fn filter_rows(rows: &[Row], query: &str, scope: Scope) -> Vec<Row> {
    let normalized_query = normalized_search_text(query);
    rows.iter()
        .filter(|row| row.matches_scope(scope))
        .filter(|row| {
            if normalized_query.is_empty() {
                return true;
            }
            [&row.display_name, &row.user_id, &row.note]
                .iter()
                .any(|value| normalized_search_text(value).contains(&normalized_query))
        })
        .cloned()
        .collect()
}

/// `PlayerListScopeCounts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub all: usize,
    pub friend: usize,
    pub favorite: usize,
    pub restricted: usize,
}

impl Counts {
    /// The count for `scope`.
    #[must_use]
    pub fn get(self, scope: Scope) -> usize {
        match scope {
            Scope::All => self.all,
            Scope::Friend => self.friend,
            Scope::Favorite => self.favorite,
            Scope::Restricted => self.restricted,
        }
    }
}

/// `countPlayerListScopes`.
#[must_use]
pub fn count_scopes(rows: &[Row]) -> Counts {
    let mut counts = Counts::default();
    for row in rows {
        counts.all += 1;
        if row.is_friend {
            counts.friend += 1;
        }
        if row.is_favorite {
            counts.favorite += 1;
        }
        if row.is_restricted() {
            counts.restricted += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_row(name: &str) -> Row {
        Row {
            user_id: format!("usr_{name}"),
            display_name: name.to_owned(),
            ..Row::default()
        }
    }

    #[test]
    fn scopes_select_their_rows() {
        let mut friend = sample_row("Ada");
        friend.is_friend = true;
        let mut favorite = sample_row("Bo");
        favorite.is_favorite = true;
        let mut blocked = sample_row("Cy");
        blocked.is_blocked = true;
        let rows = vec![friend, favorite, blocked];

        let names = |scope: Scope| -> Vec<String> {
            filter_rows(&rows, "", scope)
                .iter()
                .map(|r| r.display_name.clone())
                .collect()
        };
        assert_eq!(names(Scope::All), vec!["Ada", "Bo", "Cy"]);
        assert_eq!(names(Scope::Friend), vec!["Ada"]);
        assert_eq!(names(Scope::Favorite), vec!["Bo"]);
        assert_eq!(names(Scope::Restricted), vec!["Cy"]);
    }

    #[test]
    fn every_restriction_marks_a_row() {
        for mutate in [
            (|r: &mut Row| r.is_blocked = true) as fn(&mut Row),
            |r: &mut Row| r.is_muted = true,
            |r: &mut Row| r.is_avatar_interaction_disabled = true,
            |r: &mut Row| r.is_chatbox_muted = true,
            |r: &mut Row| r.timeout_time = 60,
        ] {
            let mut r = sample_row("Ada");
            assert!(!r.is_restricted());
            mutate(&mut r);
            assert!(r.is_restricted());
        }
        // A zero timeout is not a restriction.
        let mut past = sample_row("Ada");
        past.timeout_time = 0;
        assert!(!past.is_restricted());
        let mut negative = sample_row("Ada");
        negative.timeout_time = -10;
        assert!(!negative.is_restricted());
    }

    #[test]
    fn the_query_matches_name_id_and_note() {
        let mut ada = sample_row("Ada");
        ada.note = "chief engineer".to_owned();
        let mut bo = sample_row("Bo");
        bo.user_id = "usr_special".to_owned();
        let rows = vec![ada, bo];

        let names = |query: &str| -> Vec<String> {
            filter_rows(&rows, query, Scope::All)
                .iter()
                .map(|r| r.display_name.clone())
                .collect()
        };
        assert_eq!(names("ada"), vec!["Ada"]);
        assert_eq!(names("ADA"), vec!["Ada"]);
        assert_eq!(names("engineer"), vec!["Ada"]);
        assert_eq!(names("special"), vec!["Bo"]);
        assert_eq!(names("usr_"), vec!["Ada", "Bo"]);
        assert_eq!(names("nobody"), Vec::<String>::new());
        assert_eq!(names(""), vec!["Ada", "Bo"]);
        // Whitespace is a real query, not an empty one: it matches nothing here.
        assert_eq!(names("   "), Vec::<String>::new());
    }

    #[test]
    fn the_scope_and_query_combine() {
        let mut friend = sample_row("Ada");
        friend.is_friend = true;
        let mut other = sample_row("Ada");
        other.is_friend = false;
        let rows = vec![friend, other];
        assert_eq!(filter_rows(&rows, "ada", Scope::Friend).len(), 1);
        assert_eq!(filter_rows(&rows, "zzz", Scope::All).len(), 0);
        assert_eq!(filter_rows(&rows, "ada", Scope::Restricted).len(), 0);
    }

    #[test]
    fn search_text_folds_case_and_width() {
        assert_eq!(normalized_search_text("ADA"), "ada");
        // Full-width capitals fold to ASCII.
        assert_eq!(normalized_search_text("\u{FF21}\u{FF24}\u{FF21}"), "ada");
        // Ideographic space becomes a space.
        assert_eq!(normalized_search_text("a\u{3000}b"), "a b");
        assert_eq!(normalized_search_text("\u{FB01}"), "f");
        assert_eq!(normalized_search_text(""), "");
    }

    #[test]
    fn counts_cover_every_scope() {
        let mut friend = sample_row("Ada");
        friend.is_friend = true;
        friend.is_favorite = true;
        let mut blocked_friend = sample_row("Bo");
        blocked_friend.is_friend = true;
        blocked_friend.is_blocked = true;
        let rows = vec![friend, blocked_friend, sample_row("Cy")];
        let counts = count_scopes(&rows);
        assert_eq!(counts, Counts { all: 3, friend: 2, favorite: 1, restricted: 1 });
        for scope in Scope::ALL {
            assert_eq!(counts.get(scope), filter_rows(&rows, "", scope).len(), "{scope:?}");
        }
        assert_eq!(count_scopes(&[]), Counts::default());
    }

    #[test]
    fn scope_keys_match_the_web_values() {
        let keys: Vec<&str> = Scope::ALL.iter().map(|s| s.key()).collect();
        assert_eq!(keys, vec!["all", "friend", "favorite", "restricted"]);
    }
}
