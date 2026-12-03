use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::components;
use crate::state::{Route, State};
use crate::theme::Palette;

use crate::pages::{empty, table_of};

pub fn favorites(s: &State, p: &Palette, kind: crate::favorites::Kind) -> Vec<El> {
    crate::favoritespage::page(s, p, kind)
}

pub fn groups(s: &State, p: &Palette, route: Route) -> Vec<El> {
    // The order comes from the ported normaliser, so a stored order applies.
    let ids: Vec<String> = s.group_rows.iter().map(|row| row.id.clone()).collect();
    let order = crate::groups::normalize_group_order(&s.group_order, &ids);
    let mut list = col().key("group-rows").w_full().gap(1.0);
    for (position, id) in order.iter().enumerate() {
        let Some(group) = s.group_rows.iter().find(|row| &row.id == id) else {
            continue;
        };
        list = list.child(
            row()
                .key(format!("group-{id}"))
                .role("row")
                .w_full()
                .h(36.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(format!("{position}"))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(group.display_name.clone())
                        .font(type_::BODY)
                        .color(p.theme.text),
                )
                .child(
                    text(group.members.to_string())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    if s.group_rows.is_empty() {
        return empty(
            p,
            &format!("{}-empty", route.slug().as_key()),
            "view.my_groups.empty_title",
            "view.my_groups.empty_description",
        );
    }
    vec![list]
}

pub fn notifications(s: &State, p: &Palette) -> Vec<El> {
    let entries: Vec<crate::notifications::DrawerEntry> = s
        .notification_rows
        .iter()
        .map(|row| crate::notifications::DrawerEntry {
            notification_type: Some(row.kind.clone()),
            is_unseen: row.unseen,
            created_at: Some(row.at.clone()),
        })
        .collect();
    let groups = crate::notifications::group_drawer_entries(&entries);
    if entries.is_empty() {
        return empty(
            p,
            "notifications-empty",
            "empty_state.notifications_title",
            "empty_state.notifications_description",
        );
    }
    let mut list = col().key("notification-rows").w_full().gap(2.0);
    let mut cursor = 0usize;
    for bucket in crate::notifications::LIFECYCLE_ORDER {
        let bucket_entries = groups.bucket(bucket);
        list = list.child(components::section_header(
            p,
            &format!("notification-group-{}", bucket.key()),
            bucket.key(),
        ));
        for _ in bucket_entries {
            if let Some(source) = s.notification_rows.get(cursor) {
                list = list.child(
                    row()
                        .key(format!("notification-{cursor}"))
                        .w_full()
                        .h(32.0)
                        .px(space::S2)
                        .items_center()
                        .gap(space::S2)
                        .fill(if source.unseen { p.theme.hover } else { p.theme.card })
                        .border(1.0, p.theme.separator)
                        .child(
                            text(source.title.clone())
                                .font(type_::LABEL)
                                .color(p.theme.text),
                        )
                        .child(
                            text(source.kind.clone())
                                .font(type_::MONO_CAPTION)
                                .color(p.theme.text_secondary),
                        ),
                );
            }
            cursor += 1;
        }
    }
    vec![list]
}

pub fn my_avatars(s: &State, p: &Palette) -> Vec<El> {
    if s.avatar_rows.is_empty() {
        return empty(
            p,
            "avatars-empty",
            "empty_state.my_avatars_title",
            "empty_state.my_avatars_description",
        );
    }
    let mut list = col().key("avatar-rows").w_full().gap(1.0);
    for avatar in &s.avatar_rows {
        let platforms = crate::avatars::available_platforms(avatar.unity_packages.as_ref());
        let mut badges = String::new();
        if platforms.is_pc {
            badges.push_str("PC ");
        }
        if platforms.is_quest {
            badges.push_str("Quest ");
        }
        if platforms.is_ios {
            badges.push_str("iOS");
        }
        list = list.child(
            row()
                .key(format!("avatar-{}", avatar.id))
                .w_full()
                .h(36.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(avatar.name.clone())
                        .font(type_::BODY)
                        .color(p.theme.text),
                )
                .child(
                    text(if avatar.current { "[x] current" } else { "" }.to_owned())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(badges)
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![list]
}

pub fn activity(s: &State, p: &Palette) -> Vec<El> {
    let mut list = col().key("activity-rows").w_full().gap(2.0);
    let raw = &s.activity_hours;
    if raw.len() == crate::activity::hours_len() {
        let totals = crate::activity::hour_totals(raw);
        let peak = crate::activity::peak_hour(raw);
        let late = crate::activity::late_night_share(raw);
        list = list.child(
            row()
                .key("activity-summary")
                .w_full()
                .gap(space::S2)
                .child(
                    text(format!(
                        "peak {}:00 · late night {}%",
                        peak.unwrap_or(0),
                        late
                    ))
                    .font(type_::MONO_CAPTION)
                    .color(p.theme.text_secondary),
                ),
        );
        let max = totals.iter().copied().max().unwrap_or(0).max(1);
        for (hour, total) in totals.iter().enumerate() {
            let width = (*total as f32 / max as f32) * 100.0;
            list = list.child(
                row()
                    .key(format!("activity-hour-{hour}"))
                    .w_full()
                    .h(18.0)
                    .items_center()
                    .gap(space::S2)
                    .child(
                        text(format!("{hour:02}"))
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    )
                    .child(
                        el()
                            .key(format!("activity-bar-{hour}"))
                            .w(width.max(0.0))
                            .h_full()
                            .radius(radius::SM)
                            .fill(p.accent),
                    ),
            );
        }
    } else {
        list = list.child(components::card(
            p,
            "activity-empty",
            "No activity yet",
            "Play for a while to build the heatmap",
        ));
    }
    vec![list]
}

pub fn mutual(s: &State, p: &Palette) -> Vec<El> {
    let filters = crate::mutual::Filters {
        search_query: s.mutual_query.clone(),
        min_degree: s.mutual_min_degree,
        focused_community: None,
    };
    let filtered = crate::mutual::apply_filters(&s.mutual_graph, &filters, |_| Some(0));
    let isolated = crate::mutual::count_isolated(&filtered);
    if s.mutual_graph.nodes.is_empty() {
        return empty(
            p,
            "mutual-empty",
            "view.charts.empty.no_cached_mutual_graph_yet",
            "empty_state.mutual_friends_description",
        );
    }
    let mut list = col().key("mutual-nodes").w_full().gap(1.0);
    for node in &filtered.nodes {
        list = list.child(
            row()
                .key(format!("mutual-node-{}", node.id))
                .w_full()
                .h(28.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(node.label.clone())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(format!("degree {}", node.degree))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        row()
            .key("mutual-summary")
            .w_full()
            .gap(space::S2)
            .child(
                text(format!(
                    "{} nodes · {} links · {} isolated · {} unavailable",
                    filtered.nodes.len(),
                    filtered.links.len(),
                    isolated.no_connections,
                    isolated.unavailable
                ))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
            ),
        list,
    ]
}

pub fn moderation(s: &State, p: &Palette, route: Route) -> Vec<El> {
    let mut rows = col().key("moderation-rows").w_full().gap(1.0);
    let entries: Vec<&crate::state::ModerationEntry> = s
        .moderation_rows
        .iter()
        .filter(|entry| crate::moderation::matches_search(&entry.row, &s.moderation_query))
        .collect();
    if entries.is_empty() {
        return empty(
            p,
            "moderation-empty",
            "view.moderation.empty.no_moderation_rows_match_the_current_filters",
            "view.moderation.label.broaden_the_type_filters_or_search_query_to_see_more_results",
        );
    }
    for entry in entries {
        let label = crate::moderation::type_label(&entry.row.moderation_type, |_| None);
        rows = rows.child(
            row()
                .key(format!("moderation-{}", crate::moderation::row_key(&entry.row)))
                .role("row")
                .w_full()
                .h(32.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(entry.row.created.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(text(label).font(type_::LABEL).color(p.theme.text))
                .child(
                    text(format!(
                        "{} -> {}",
                        entry.row.source_display_name, entry.row.target_display_name
                    ))
                    .font(type_::LABEL)
                    .color(p.theme.text_secondary),
                ),
        );
    }
    let _ = route;
    vec![rows]
}

#[path = "pagesdatatools_part.rs"]
mod part;
pub use part::*;
