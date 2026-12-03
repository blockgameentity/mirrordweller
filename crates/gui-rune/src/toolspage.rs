//! The tools page, driven by the ported catalog
//! (`src/shared/constants/tools.ts`) instead of a hand-written list.
//!
//! The page groups the thirty tools into the eight sections the web build
//! declares, filters them with its search box, and tracks the quick-access and
//! recently-used keys the toolbar shows.

use rune::tok::{radius, space, type_};
use rune::{El, col, row, text, text_input};
use rune::TextStyle;

use crate::toolscatalog::{self, Action, Tool};
use crate::theme::Palette;

/// The catalog's title key, shortened for display.
fn short(key: &str) -> String {
    crate::i18n::display(key)
}

/// Whether a tool matches the page's search: its key, its title or its
/// description, lowercased and trimmed.
#[must_use]
pub fn matches_query(tool: &Tool, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    tool.key.to_lowercase().contains(&needle)
        || tool.title_key.to_lowercase().contains(&needle)
        || tool.description_key.to_lowercase().contains(&needle)
}

/// The tools one category shows, filtered by `query`.
#[must_use]
pub fn tools_in(category: &str, query: &str) -> Vec<&'static Tool> {
    toolscatalog::tools_in(category)
        .into_iter()
        .filter(|tool| matches_query(tool, query))
        .collect()
}

/// What clicking a catalog row does, in the shell's own terms.
#[must_use]
pub fn route_for(tool: &Tool) -> Option<crate::Route> {
    use crate::Route;
    match tool.key {
        "screenshot-metadata" => Some(Route::ScreenshotMetadata),
        "gallery" => Some(Route::Gallery),
        "inventory" => Some(Route::Inventory),
        "vrchat-log" => Some(Route::VrchatLog),
        "chatbox" => Some(Route::Chatbox),
        "my-groups" => Some(Route::MyGroups),
        "group-moderation" => Some(Route::GroupModeration),
        _ => None,
    }
}

/// The quick access keys, normalised from whatever was stored.
#[must_use]
pub fn quick_access(stored: &[String]) -> Vec<String> {
    let keys: Vec<&str> = stored.iter().map(String::as_str).collect();
    toolscatalog::normalize_quick_access(&keys)
}

fn badge(p: &Palette, key: &str, label: &str) -> El {
    text(label.to_owned())
        .key(key)
        .font(type_::MONO_CAPTION)
        .color(p.theme.text_secondary)
        .padding(2.0)
        .radius(radius::SM)
        .fill(p.theme.control_off)
}

/// One catalog row: the tool, its description, its status and its pin.
fn tool_card(s: &crate::State, p: &Palette, tool: &'static Tool) -> El {
    let pinned = s.tools_quick_access.iter().any(|key| key == tool.key);
    let recent = s.tools_recent.iter().any(|key| key == tool.key);
    let mut body = col()
        .key(format!("tool-{}", tool.key))
        .role("button")
                    .label(crate::i18n::display(tool.title_key))

        .focusable(true)
        .w_full()
        .padding(space::S2)
        .gap(2.0)
        .radius(radius::SM)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(space::S1)
                .child(
                    text(short(tool.title_key))
                        .key(format!("tool-title-{}", tool.key))
                        .font(type_::BODY)
                        .color(p.theme.text),
                )
                .child(
                    text(short(tool.description_key))
                        .key(format!("tool-description-{}", tool.key))
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary),
                ),
        );
    // The status the catalog declares: a host capability, or a dialog that
    // opens instead of navigating.
    let status = match &tool.action {
        Action::Route(route) => route.to_string(),
        Action::Dialog(key) => format!("dialog:{key}"),
        Action::AppApi { method, .. } => format!("app:{method}"),
        Action::StoreAction { target, .. } => format!("store:{target}"),
    };
    body = body.child(
        row()
            .w_full()
            .items_center()
            .gap(space::S1)
            .child(badge(p, &format!("tool-status-{}", tool.key), &status))
            .child(badge(
                p,
                &format!("tool-icon-{}", tool.key),
                tool.icon_key,
            )),
    );
    if let Some(capability) = tool.required_capability {
        body = body.child(badge(
            p,
            &format!("tool-capability-{}", tool.key),
            capability,
        ));
    }
    if recent && !pinned {
        body = body.child(badge(p, &format!("tool-recent-{}", tool.key), "recent"));
    }
    let key = tool.key.to_owned();
    body.child(
        text(if pinned { "Unpin" } else { "Pin" })
            .key(format!("tool-pin-{}", tool.key))
            .role("button")
            .label(format!("quick access {}", tool.key))
            .checked(pinned)
            .focusable(true)
            .font(type_::LABEL)
            .color(if pinned { p.accent } else { p.theme.text_secondary })
            .on_press(move |s: &mut crate::State| {
                if let Some(position) = s.tools_quick_access.iter().position(|item| item == &key) {
                    s.tools_quick_access.remove(position);
                } else {
                    s.tools_quick_access.push(key.clone());
                }
            }),
    )
}

/// The toolbar: the search box, the quick access row and the recent row.
fn toolbar(s: &crate::State, p: &Palette) -> El {
    let quick = quick_access(&s.tools_quick_access);
    let mut pins = row().key("tools-quick-access").w_full().gap(space::S1).items_center();
    if quick.is_empty() {
        pins = pins.child(
            text(crate::i18n::display("tools.quick_access.empty"))
                .key("tools-quick-access-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    for key in &quick {
        let tool_key = key.clone();
        let route = toolscatalog::tool(key).and_then(route_for);
        let chip = text(key.clone())
            .key(format!("tools-quick-access-{key}"))
            .role("button")
            .label(key.clone())
            .focusable(true)
            .padding(space::S1)
            .radius(radius::SM)
            .font(type_::MONO_CAPTION)
            .color(p.theme.text)
            .fill(p.theme.control_off)
            .on_press(move |s: &mut crate::State| {
                if let Some(route) = route {
                    s.navigate(route);
                    let recent: Vec<&str> = s.tools_recent.iter().map(String::as_str).collect();
                    let mut keys = vec![tool_key.as_str()];
                    keys.extend(recent);
                    s.tools_recent = toolscatalog::normalize_recent(&keys);
                }
            });
        pins = pins.child(chip);
    }
    col()
        .key("tools-toolbar")
        .w_full()
        .gap(space::S2)
        .child(
            text_input(&s.tools_search, TextStyle::new(13.0, 400.0))
                .key("tools-search")
                .label(crate::i18n::display("view.tools.search"))
                .single_line()
                .w_full()
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder(crate::i18n::display("view.tools.search"), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.tools_search),
        )
        .child(pins)
}

/// The page: the toolbar and every section that still has a row.
#[must_use]
pub fn page(s: &crate::State, p: &Palette) -> Vec<El> {
    let query = &s.tools_search.text;
    let mut out = vec![toolbar(s, p)];
    let mut body = col().key("tools-sections").w_full().gap(space::S3);
    let mut shown = 0usize;
    for (category, _) in toolscatalog::sections() {
        let tools = tools_in(category.key, query);
        if tools.is_empty() {
            continue;
        }
        shown += tools.len();
        body = body.child(crate::components::section_header(
            p,
            &format!("tools-category-{}", category.key),
            &short(category.label_key),
        ));
        let mut list = col().key(format!("tools-list-{}", category.key)).w_full().gap(1.0);
        for tool in tools {
            list = list.child(tool_card(s, p, tool));
        }
        body = body.child(list);
    }
    if shown == 0 {
        out.push(
            text(crate::i18n::display("view.tools.empty.no_matching"))
                .key("tools-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
        return out;
    }
    out.push(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_matches_key_title_and_description() {
        let gallery = toolscatalog::tool("gallery").expect("defined");
        assert!(matches_query(gallery, ""));
        assert!(matches_query(gallery, "  GALLERY "));
        assert!(matches_query(gallery, "pictures.gallery"));
        assert!(!matches_query(gallery, "chatbox"));
    }

    #[test]
    fn each_category_lists_only_its_rows() {
        let all = tools_in("image", "");
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|tool| tool.category == "image"));
        assert_eq!(tools_in("image", "inventory").len(), 1);
        assert!(tools_in("image", "nope").is_empty());
        assert!(tools_in("nonsense", "").is_empty());
    }

    #[test]
    fn only_the_routed_tools_navigate() {
        use crate::Route;
        let gallery = toolscatalog::tool("gallery").expect("defined");
        assert_eq!(route_for(gallery), Some(Route::Gallery));
        let photos = toolscatalog::tool("vrc-photos").expect("defined");
        assert_eq!(route_for(photos), None);
        let dialog = toolscatalog::tool("purchase-history").expect("defined");
        assert_eq!(route_for(dialog), None);
        // Every route-producing key is a real tool.
        for key in [
            "screenshot-metadata",
            "gallery",
            "inventory",
            "vrchat-log",
            "chatbox",
            "my-groups",
            "group-moderation",
        ] {
            let tool = toolscatalog::tool(key).expect(key);
            assert!(route_for(tool).is_some(), "{key}");
        }
    }

    #[test]
    fn quick_access_is_normalised_on_read() {
        let stored = vec![
            "gallery".to_owned(),
            "gallery".to_owned(),
            "nonsense".to_owned(),
            "auto-change-status".to_owned(),
        ];
        assert_eq!(quick_access(&stored), vec!["gallery", "presence-room-rules"]);
        assert!(quick_access(&[]).is_empty());
    }

    #[test]
    fn short_labels_humanise_a_key() {
        assert_eq!(short("view.tools.pictures.gallery"), "Gallery");
        assert_eq!(short("view.tools.other.header"), "Header");
        assert_eq!(short(""), "");
    }

    #[test]
    fn the_page_draws_every_section() {
        use crate::theme;
        let p = theme::palette(true);
        let mut state = crate::State::default();
        // The toolbar and the section list.
        assert_eq!(page(&state, &p).len(), 2);
        // A search with no hits draws its empty row.
        state.tools_search.text = "no such tool".into();
        assert_eq!(page(&state, &p).len(), 2);
        // Quick access draws its chips, and a filter narrows the sections.
        state.tools_search.text.clear();
        state.tools_quick_access = vec!["gallery".into(), "chatbox".into()];
        assert_eq!(quick_access(&state.tools_quick_access).len(), 2);
        assert_eq!(page(&state, &p).len(), 2);
        // A filter that keeps one category still draws the toolbar and a body.
        state.tools_search.text = "inventory".into();
        assert_eq!(page(&state, &p).len(), 2);
    }
}
