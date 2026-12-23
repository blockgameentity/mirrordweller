//! The search page's request builders and result panels, ported from
//! `src/features/search/searchRequests.ts`, `searchTypes.ts`,
//! `SearchPage.tsx`, `SearchControlBand.tsx` and `SearchResultParts.tsx`.
//!
//! The page has five tabs (`hot` plus the four entity kinds). Each tab builds
//! its own request from the search text and the view options, and draws its
//! results as cards or rows; the VRChat calls themselves belong to the backend,
//! so this module owns the request shape and the rendering.

use serde_json::{Value, json};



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

#[path = "searchpage_part.rs"]
mod part;
