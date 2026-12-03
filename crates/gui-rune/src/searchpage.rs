//! The search page's request builders and result panels, ported from
//! `src/features/search/searchRequests.ts`, `searchTypes.ts`,
//! `SearchPage.tsx`, `SearchControlBand.tsx` and `SearchResultParts.tsx`.
//!
//! The page has five tabs (`hot` plus the four entity kinds). Each tab builds
//! its own request from the search text and the view options, and draws its
//! results as cards or rows; the VRChat calls themselves belong to the backend,
//! so this module owns the request shape and the rendering.

use serde_json::{Value, json};

use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::searchsizes::Tab;
use crate::theme::Palette;

/// The `hot` tab: the trending worlds, which no request builds.
pub const HOT: &str = "hot";

/// `SearchPageTab`: a `SearchActiveTab` or `hot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTab {
    Hot,
    Kind(Tab),
}

impl Default for PageTab {
    /// The page opens on the user tab, as `useSearchPageFilters` does.
    fn default() -> Self {
        Self::Kind(Tab::User)
    }
}

impl PageTab {
    /// Every tab, in the order the control band offers them.
    pub const ALL: [PageTab; 5] = [
        PageTab::Kind(Tab::User),
        PageTab::Kind(Tab::World),
        PageTab::Kind(Tab::Avatar),
        PageTab::Kind(Tab::Group),
        PageTab::Hot,
    ];

    /// The tab's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Hot => HOT,
            Self::Kind(kind) => kind.key(),
        }
    }

    /// Parses a stored tab key, defaulting to the user tab.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value.trim() {
            HOT => Self::Hot,
            "world" => Self::Kind(Tab::World),
            "avatar" => Self::Kind(Tab::Avatar),
            "group" => Self::Kind(Tab::Group),
            _ => Self::Kind(Tab::User),
        }
    }

    /// The entity kind, when the tab searches one.
    #[must_use]
    pub fn kind(self) -> Option<Tab> {
        match self {
            Self::Hot => None,
            Self::Kind(kind) => Some(kind),
        }
    }
}

/// `SearchWorldCategory`: one world ordering the view menu offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldCategory {
    pub index: Option<String>,
    pub sort_heading: Option<String>,
    pub sort_order: Option<String>,
    pub sort_ownership: Option<String>,
    pub tag: Option<String>,
}

/// `replaceBioSymbols`: the lookalike characters VRChat's search accepts are
/// folded back to the ASCII a person typed, whitespace collapses and trailing
/// space goes.
#[must_use]
pub fn replace_bio_symbols(value: &str) -> String {
    const SYMBOLS: [(char, char); 26] = [
        ('@', '＠'),
        ('#', '＃'),
        ('$', '＄'),
        ('%', '％'),
        ('&', '＆'),
        ('=', '＝'),
        ('+', '＋'),
        ('/', '⁄'),
        ('\\', '＼'),
        (';', ';'),
        (':', '˸'),
        (',', '‚'),
        ('?', '？'),
        ('!', 'ǃ'),
        ('"', '＂'),
        ('<', '≺'),
        ('>', '≻'),
        ('.', '․'),
        ('^', '＾'),
        ('{', '｛'),
        ('}', '｝'),
        ('[', '［'),
        (']', '］'),
        ('(', '（'),
        (')', '）'),
        ('|', '｜'),
    ];
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        let mut replaced = c;
        for (ascii, lookalike) in SYMBOLS {
            if c == lookalike {
                replaced = ascii;
                break;
            }
        }
        // `*` is the last entry in the web table: its lookalike folds back too.
        if c == '∗' {
            replaced = '*';
        }
        out.push(replaced);
    }
    // Runs of spaces collapse to one, and trailing space goes.
    let mut collapsed = String::with_capacity(out.len());
    let mut last_space = false;
    for c in out.chars() {
        if c == ' ' {
            if !last_space {
                collapsed.push(c);
            }
            last_space = true;
        } else {
            collapsed.push(c);
            last_space = false;
        }
    }
    collapsed.trim_end().to_owned()
}

/// `buildWorldSearchRequest`: `{ categoryIndex, option, params }`.
#[must_use]
pub fn world_request(
    search_text: &str,
    category: Option<&WorldCategory>,
    include_community_labs: bool,
    page_size: u32,
    offset: u32,
) -> Value {
    let mut params = json!({
        "n": page_size,
        "offset": offset,
    });
    let mut option: Option<&str> = None;
    match category.and_then(|category| category.sort_heading.as_deref()) {
        Some("featured") => {
            params["sort"] = json!("order");
            params["featured"] = json!(true);
        }
        Some("trending") => {
            params["sort"] = json!("popularity");
            params["featured"] = json!(false);
        }
        Some("updated") => params["sort"] = json!("updated"),
        Some("created") => params["sort"] = json!("created"),
        Some("publication") => params["sort"] = json!("publicationDate"),
        Some("shuffle") => params["sort"] = json!("shuffle"),
        Some("active") => option = Some("active"),
        Some("recent") => option = Some("recent"),
        Some("favorite") => option = Some("favorites"),
        Some("labs") => params["sort"] = json!("labsPublicationDate"),
        Some("heat") => {
            params["sort"] = json!("heat");
            params["featured"] = json!(false);
        }
        _ => {
            params["sort"] = json!("relevance");
            params["search"] = json!(replace_bio_symbols(search_text));
        }
    }
    let ascending = category
        .and_then(|category| category.sort_order.as_deref())
        .is_some_and(|order| order == "ascending");
    params["order"] = json!(if ascending { "ascending" } else { "descending" });
    if category
        .and_then(|category| category.sort_ownership.as_deref())
        .is_some_and(|ownership| ownership == "mine")
    {
        params["user"] = json!("me");
        params["releaseStatus"] = json!("all");
    }
    if let Some(tag) = category.and_then(|category| category.tag.as_deref()) {
        params["tag"] = json!(tag);
    }
    if !include_community_labs {
        let tag = params
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        params["tag"] = json!(if tag.is_empty() {
            "system_approved".to_owned()
        } else {
            format!("{tag},system_approved")
        });
    }
    json!({
        "categoryIndex": category.and_then(|category| category.index.clone()),
        "option": option,
        "params": params,
    })
}

/// `buildGroupSearchRequest`.
#[must_use]
pub fn group_request(search_text: &str, page_size: u32, offset: u32) -> Value {
    json!({
        "params": {
            "n": page_size,
            "offset": offset,
            "query": replace_bio_symbols(search_text),
        }
    })
}

/// `buildAvatarSearchRequest`.
#[must_use]
pub fn avatar_request(search_text: &str, provider: &str, offset: u32) -> Value {
    json!({
        "provider": provider,
        "query": search_text,
        "offset": offset,
    })
}

/// `buildUserSearchRequest`.
#[must_use]
pub fn user_request(
    search_text: &str,
    sort_by_last_logged_in: bool,
    page_size: u32,
    offset: u32,
) -> Value {
    json!({
        "params": {
            "n": page_size,
            "offset": offset,
            "search": search_text,
            "customFields": "displayName",
            "sort": if sort_by_last_logged_in { "last_login" } else { "relevance" },
        }
    })
}

/// One row of the user, group or avatar list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResultRow {
    pub id: String,
    pub name: String,
    /// A user's trust label, a group's member count, a world's author.
    pub meta: String,
    pub description: String,
    /// The user's online count, for a world card.
    pub occupants: u32,
}

/// Implements the page's search over a local table of results.
///
/// The real page asks VRChat; the GUI keeps the request shape above and draws
/// whatever the backend returned, so a row set is all the view needs.
#[must_use]
pub fn filter_rows(rows: &[ResultRow], query: &str) -> Vec<ResultRow> {
    // The query is trimmed and lowercased, as `normalizeSearchValue` does for
    // the page's own filtering; `replaceBioSymbols` only runs on the request.
    let needle = replace_bio_symbols(query).trim().to_lowercase();
    if needle.trim().is_empty() {
        return rows.to_vec();
    }
    rows.iter()
        .filter(|row| row.name.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// A search result card, the `SearchMediaCard` and `SearchEntityCard` the four
/// panels draw.
fn card(p: &Palette, tab: Tab, entry: &ResultRow) -> El {
    let row = entry;
    let media = tab == Tab::World || tab == Tab::Avatar;
    let mut body = if media {
        col()
            .key(format!("search-card-{}", row.id))
            .role("button")
            .label(row.name.clone())
            .focusable(true)
            .w_full()
            .gap(0.0)
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .child(
                el()
                    .key(format!("search-card-image-{}", row.id))
                    .w_full()
                    .h(120.0)
                    .fill(p.theme.control_off)
                    .center()
                    .child(
                        text(row.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default())
                            .font(type_::TITLE)
                            .color(p.theme.text_secondary),
                    ),
            )
    } else {
        rune::row()
            .key(format!("search-card-{}", row.id))
            .role("button")
            .label(row.name.clone())
            .focusable(true)
            .w_full()
            .padding(space::S2)
            .gap(space::S2)
            .items_center()
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .child(
                el()
                    .key(format!("search-card-image-{}", row.id))
                    .size(48.0, 48.0)
                    .radius(24.0)
                    .fill(p.theme.control_off),
            )
    };
    let mut details = col().grow(1.0).padding(space::S1).gap(1.0).child(
        text(row.name.clone())
            .key(format!("search-card-title-{}", row.id))
            .font(type_::BODY)
            .color(p.theme.text),
    );
    if !row.meta.is_empty() {
        details = details.child(
            text(row.meta.clone())
                .key(format!("search-card-meta-{}", row.id))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        );
    }
    if !row.description.is_empty() {
        details = details.child(
            text(replace_bio_symbols(&row.description))
                .key(format!("search-card-description-{}", row.id))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    if media && row.occupants > 0 {
        details = details.child(
            text(format!("{} online", row.occupants))
                .key(format!("search-card-occupants-{}", row.id))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        );
    }
    body = body.child(details);
    body
}

#[path = "searchpage_part.rs"]
mod part;
pub use part::*;
