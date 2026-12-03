//! Tool pages: the log viewer, chatbox editor, community themes, the tools
//! index and the dashboard widgets, split from [`crate::pagesdatatools`] so
//! every file stays inside the size cap.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::components;
use crate::state::State;
use crate::theme::Palette;

use crate::pages::empty;


pub fn vrchat_log(s: &State, p: &Palette) -> Vec<El> {
    use crate::vrchatlog::{self, Matcher};
    let query = &s.log_query;
    let matcher = Matcher::build(query, s.log_case_sensitive, s.log_regex);
    let current = s.log_current_file.as_str();
    let entries: Vec<&vrchatlog::Entry> = s
        .log_entries
        .iter()
        .filter(|entry| current.is_empty() || entry.file_name == current)
        .filter(|entry| s.log_levels.contains(&entry.level))
        .filter(|entry| match &matcher {
            None => true,
            Some(matcher) => !matcher.split(&vrchatlog::entry_message_text(entry))
                .iter()
                .filter(|segment| segment.matched)
                .collect::<Vec<_>>()
                .is_empty(),
        })
        .collect();
    let mut list = col().key("log-rows").w_full().gap(0.0);
    for entry in entries.iter().take(vrchatlog::TAIL_LIMIT) {
        list = list.child(
            row()
                .key(vrchatlog::entry_key(entry))
                .w_full()
                .h(vrchatlog::ROW_HEIGHT)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(entry.timestamp.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(entry.level.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(vrchatlog::entry_message_text(entry))
                        .font(type_::LABEL)
                        .color(p.theme.text),
                ),
        );
    }
    vec![
        row()
            .key("log-toolbar")
            .w_full()
            .gap(space::S2)
            .child(
                text(format!(
                    "{} entries · {} levels · follow {}",
                    entries.len(),
                    s.log_levels.len(),
                    s.log_follow_latest
                ))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
            ),
        row()
            .key("log-header")
            .w_full()
            .h(vrchatlog::HEADER_HEIGHT)
            .px(space::S2)
            .items_center()
            .gap(space::S2)
            .border(1.0, p.theme.separator)
            .child(
                text("time".to_owned())
                    .font(type_::SECTION)
                    .color(p.theme.text_secondary),
            )
            .child(
                text("level".to_owned())
                    .font(type_::SECTION)
                    .color(p.theme.text_secondary),
            )
            .child(
                text("message".to_owned())
                    .font(type_::SECTION)
                    .color(p.theme.text_secondary),
            ),
        list,
    ]
}

pub fn chatbox(s: &State, p: &Palette) -> Vec<El> {
    let mut pages = col().key("chatbox-pages").w_full().gap(1.0);
    for page in &s.chatbox_pages {
        let status = crate::chatbox::Status {
            activity_is_status: true,
            page_count: s.chatbox_pages.len() as u32,
            pause_reason_present: false,
            page_duration_seconds: Some(i64::from(page.seconds)),
            page_elapsed_seconds: Some(0),
        };
        let remaining = crate::chatbox::seconds_until_next_page(&status, 0, 0).unwrap_or(0);
        pages = pages.child(
            row()
                .key(format!("chatbox-page-{}", page.id))
                .w_full()
                .h(32.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(page.id.clone())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(format!("{}s · next in {}s", page.seconds, remaining))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(format!("{} lines", page.lines.len()))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let mut lines = col().key("chatbox-lines").w_full().gap(1.0);
    for line in s.chatbox_pages.first().map(|page| &page.lines).into_iter().flatten() {
        lines = lines.child(
            row()
                .key(format!("chatbox-line-{}", line.id))
                .w_full()
                .h(24.0)
                .px(space::S2)
                .gap(space::S2)
                .items_center()
                .child(
                    text(line.template.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text),
                )
                .child(
                    text(format!(
                        "{} vars",
                        crate::chatbox::template_variables(&line.template).len()
                    ))
                    .font(type_::MONO_CAPTION)
                    .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        row()
            .key("chatbox-summary")
            .w_full()
            .child(
                text(format!(
                    "{} pages · {} variables · {} chars",
                    s.chatbox_pages.len(),
                    crate::chatbox::VARIABLES.len(),
                    crate::chatbox::char_count(&s.chatbox_draft)
                ))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
            ),
        pages,
        lines,
    ]
}

pub fn themes(s: &State, p: &Palette) -> Vec<El> {
    let mut list = col().key("theme-rows").w_full().gap(2.0);
    for theme in &s.community_themes {
        let resolved = crate::trust::resolve_theme_color(&theme.color);
        list = list.child(
            row()
                .key(format!("theme-{}", theme.id))
                .w_full()
                .h(36.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    el()
                        .key(format!("theme-swatch-{}", theme.id))
                        .size(16.0, 16.0)
                        .radius(radius::SM)
                        .fill(p.accent),
                )
                .child(
                    text(theme.name.clone())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(format!("{} · {}", resolved.label, theme.author))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    if s.community_themes.is_empty() {
        return empty(
            p,
            "themes-empty",
            "empty_state.installed_themes_title",
            "empty_state.installed_themes_description",
        );
    }
    vec![list]
}

pub fn tools(s: &State, p: &Palette) -> Vec<El> {
    crate::toolspage::page(s, p)
}

pub fn dashboard(s: &State, p: &Palette) -> Vec<El> {
    let mut list = col().key("dashboard-widgets").w_full().gap(2.0);
    for widget in &s.dashboard_widgets {
        let panels = crate::dashboard::panel_config(Some(widget));
        list = list.child(components::card(
            p,
            &format!(
                "dashboard-widget-{}",
                crate::dashboard::resolve_panel_key(Some(widget)).unwrap_or_default()
            ),
            &crate::dashboard::resolve_panel_key(Some(widget)).unwrap_or_default(),
            &format!("{} config keys", panels.len()),
        ));
    }
    if s.dashboard_widgets.is_empty() {
        return empty(
            p,
            "dashboard-empty",
            "dashboard.empty",
            "empty_state.dashboard_description",
        );
    }
    vec![list]
}