use super::*;

/// `normalizeSidebarFilterQuery`: trimmed and lowercased.
#[must_use]
pub fn normalize_filter(query: &str) -> String {
    query.trim().to_lowercase()
}

/// `friendMatchesSidebarFilterQuery`: the display name, name or username.
#[must_use]
pub fn friend_matches(friend: &FriendRow, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    [
        friend.display_name.as_str(),
        friend.platform.as_str(),
        friend.id.as_str(),
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(query))
}

/// The friends the panel lists: the filter applied, then the ported status
/// sort, so online friends come first.
#[must_use]
pub fn listed_friends(s: &State) -> Vec<&FriendRow> {
    let query = normalize_filter(&s.side_panel_filter.text);
    let mut friends: Vec<&FriendRow> = s
        .friends
        .iter()
        .filter(|friend| friend_matches(friend, &query))
        .collect();
    friends.sort_by(|left, right| {
        let rank = |status: &str| {
            crate::presence::status_from_value(status).map_or(4, |status| status.sort_rank())
        };
        rank(&left.status)
            .cmp(&rank(&right.status))
            .then_with(|| left.display_name.to_lowercase().cmp(&right.display_name.to_lowercase()))
    });
    friends
}

/// The world-room tab the panel shows, when it is one.
#[must_use]
pub fn is_world_rooms(layout: &[TabItem], tab: &str) -> bool {
    layout
        .iter()
        .any(|item| matches!(item, TabItem::WorldRooms { id, .. } if id == tab))
}

/// The filter field's placeholder, by the active tab.
#[must_use]
pub fn filter_placeholder(layout: &[TabItem], tab: &str) -> &'static str {
    if tab == SystemTab::Groups.key() {
        "side_panel.filter_groups"
    } else if is_world_rooms(layout, tab) {
        "side_panel.filter_instances"
    } else {
        "side_panel.filter_friends"
    }
}

/// The active tab, falling back to friends when the stored one is hidden.
#[must_use]
pub fn active_tab(layout: &[TabItem], active: &str, groups_visible: bool) -> String {
    let visible = visible_tabs(layout);
    if visible.iter().any(|item| item.id() == active) {
        return active.to_owned();
    }
    if groups_visible && active == SystemTab::Groups.key() {
        return active.to_owned();
    }
    visible
        .first()
        .map_or_else(|| SystemTab::Friends.key().to_owned(), |item| item.id().to_owned())
}

pub(super) fn tab_button(p: &Palette, item: &TabItem, active: bool, count: usize) -> El {
    let mut body = col()
        .key(format!("side-panel-tab-{}", item.id()))
        .role("tab")
        .label(item.label())
        .checked(active)
        .focusable(true)
        .w_full()
        .padding(space::S1)
        .gap(1.0)
        .items_center()
        .radius(radius::SM)
        .fill(if active { p.theme.hover } else { p.theme.card });
    body = body.child(
        el()
            .key(format!("side-panel-tab-icon-{}", item.id()))
            .size(18.0, 18.0)
            .radius(4.0)
            .fill(p.theme.control_off),
    );
    if count > 0 {
        body = body.child(
            text(count.to_string())
                .key(format!("side-panel-tab-count-{}", item.id()))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        );
    }
    let id = item.id().to_owned();
    body.on_press(move |s: &mut State| s.side_panel_tab = id.clone())
}

/// The panel: the self header, the filter row, the list and the tab rail.
#[must_use]
pub fn panel(s: &State, p: &Palette) -> El {
    let layout = &s.side_panel_layout;
    let visible = visible_tabs(layout);
    let active = active_tab(layout, &s.side_panel_tab, true);
    let friends = listed_friends(s);
    let mut list = col().key("side-panel-rows").w_full().gap(1.0).grow(1.0).min_h(0.0);
    let mut listed = 0usize;
    if active == SystemTab::Groups.key() {
        for group in &s.group_rows {
            let query = normalize_filter(&s.side_panel_filter.text);
            if !query.is_empty()
                && !group.display_name.to_lowercase().contains(&query)
                && !group.id.to_lowercase().contains(&query)
            {
                continue;
            }
            listed += 1;
            list = list.child(
                row()
                    .key(format!("side-panel-group-{}", group.id))
                    .role("row")
                    .w_full()
                    .h(32.0)
                    .px(space::S2)
                    .items_center()
                    .gap(space::S2)
                    .fill(p.theme.card)
                    .border(1.0, p.theme.separator)
                    .child(
                        text(group.display_name.clone())
                            .font(type_::LABEL)
                            .color(p.theme.text),
                    )
                    .child(
                        text(group.members.to_string())
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    ),
            );
        }
    } else {
        for friend in &friends {
            let status = crate::presence::status_from_value(&friend.status)
                .unwrap_or(crate::presence::Status::Offline);
            listed += 1;
            list = list.child(
                row()
                    .key(format!("side-panel-friend-{}", friend.id))
                    .role("row")
                    .w_full()
                    .h(if s.side_panel_compact { 28.0 } else { 40.0 })
                    .px(space::S2)
                    .items_center()
                    .gap(space::S2)
                    .fill(p.theme.card)
                    .border(1.0, p.theme.separator)
                    .child(crate::components::status_dot(
                        p,
                        &format!("side-panel-dot-{}", friend.id),
                        status,
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .child(
                                text(friend.display_name.clone())
                                    .font(type_::LABEL)
                                    .color(p.theme.text),
                            )
                            .child(
                                text(friend.location.clone())
                                    .font(type_::MONO_CAPTION)
                                    .color(p.theme.text_secondary),
                            ),
                    ),
            );
        }
    }
    if listed == 0 {
        list = list.child(
            text(crate::i18n::display("side_panel.empty.no_friends"))
                .key("side-panel-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }

    let mut rail = col().key("side-panel-rail").w(36.0).gap(1.0).padding(space::S1).items_center();
    for item in &visible {
        let count = match item {
            TabItem::System { key: SystemTab::Friends, .. } => friends.len(),
            TabItem::System { key: SystemTab::Groups, .. } => s.group_rows.len(),
            _ => 0,
        };
        rail = rail.child(tab_button(p, item, item.id() == active, count));
    }
    rail = rail.child(
        text("+".to_owned())
            .key("side-panel-add-tab")
            .role("button")
            .label(crate::i18n::display("side_panel.settings.custom_tabs.configure"))
            .focusable(true)
            .font(type_::BODY)
            .color(p.theme.text_secondary),
    );

    let placeholder = filter_placeholder(layout, &active);
    col()
        .key("side-panel")
        .w(320.0)
        .min_h(0.0)
        .h_full()
        .fill(p.theme.bg)
        .border(1.0, p.theme.separator)
        .child(
            row()
                .key("side-panel-self")
                .w_full()
                .h(40.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .border(1.0, p.theme.separator)
                .child(
                    el()
                        .key("side-panel-self-avatar")
                        .size(24.0, 24.0)
                        .radius(12.0)
                        .fill(p.theme.control_off),
                )
                .child(
                    text(s.side_panel_self_name.clone())
                        .key("side-panel-self-name")
                        .font(type_::LABEL)
                        .color(p.theme.text),
                ),
        )
        .child(
            row()
                .w_full()
                .min_h(0.0)
                .grow(1.0)
                .child(
                    col()
                        .min_w(0.0)
                        .min_h(0.0)
                        .grow(1.0)
                        .padding(space::S1)
                        .gap(space::S1)
                        .child(
                            text_input(&s.side_panel_filter, TextStyle::new(12.0, 400.0))
                                .key("side-panel-filter")
                                .label(placeholder.to_owned())
                                .single_line()
                                .w_full()
                                .h(28.0)
                                .padding(space::S1)
                                .radius(radius::SM)
                                .fill(p.theme.card)
                                .color(p.theme.text)
                                .placeholder(placeholder.to_owned(), p.theme.text_secondary)
                                .on_edit(|s: &mut State| &mut s.side_panel_filter),
                        )
                        .child(list),
                )
                .child(rail),
        )
}

#[cfg(test)]
#[path = "sidepanel_tests.rs"]
mod tests;
