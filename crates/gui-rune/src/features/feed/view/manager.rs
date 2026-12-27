//! The column manager: add, remove, name and filter the columns.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{IconButtonVariant, Button, ButtonVariant, Checkbox, Dialog, IconButton, Kit, TextInput};

use super::super::views;
use super::super::columns::group_options;
use super::super::kind::Kind;
use super::columns::describe;
use super::now_ms;
use crate::feedcolumns::{self, Column, MAX_COLUMNS};
use crate::feedtime::{FriendScope, GroupSelection};
use crate::state::State;
use crate::ui::icons;
use crate::{i18n, ui};

/// The columns being edited; they are saved when the dialog closes.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    columns: Vec<Column>,
    selected: String,
    title: TextEdit,
    restoring: bool,
}

impl Draft {
    pub fn new(columns: Vec<Column>, selected: Option<String>) -> Self {
        let selected = selected
            .or_else(|| columns.first().map(|column| column.id.clone()))
            .unwrap_or_default();
        let mut draft = Self { columns, selected: String::new(), ..Self::default() };
        draft.select(selected);
        draft
    }

    fn select(&mut self, id: String) {
        let title = self.columns.iter().find(|column| column.id == id);
        self.title = TextEdit::new(title.map(|column| column.shown_title()).unwrap_or_default());
        self.selected = id;
    }

    fn add(&mut self, id: String, title: &str) {
        if self.columns.len() >= MAX_COLUMNS {
            return;
        }
        let scope = FriendScope { kind: "all".to_owned(), ..FriendScope::default() };
        let column = feedcolumns::create_column(None, Some(title), None, &[], scope, &id);
        let new = column.id.clone();
        self.columns.push(column);
        self.select(new);
    }

    /// Removes a column; removing the last one asks for the presets instead.
    fn remove(&mut self, id: &str) {
        if self.columns.len() == 1 {
            self.restoring = true;
            return;
        }
        self.columns.retain(|column| column.id != id);
        if self.selected == id {
            let next = self.columns.first().map(|column| column.id.clone()).unwrap_or_default();
            self.select(next);
        }
    }

    fn restore(&mut self) {
        *self = Self::new(feedcolumns::default_config(), None);
    }

    fn current(&mut self) -> Option<&mut Column> {
        let id = &self.selected;
        self.columns.iter_mut().find(|column| &column.id == id)
    }
}

fn edit(s: &mut State, change: impl FnOnce(&mut Draft)) {
    if let Some(draft) = &mut s.features.feed.manager {
        change(draft);
    }
}

fn scope(s: &mut State, change: impl FnOnce(&mut FriendScope)) {
    edit(s, |draft| {
        if let Some(column) = draft.current() {
            change(&mut column.config.friend_scope);
        }
    });
}

fn close(s: &mut State) {
    let Some(draft) = s.features.feed.manager.take() else { return };
    if draft.columns != s.features.feed.prefs.columns {
        views::set_columns(s, draft.columns);
    }
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(draft) = &s.features.feed.manager else { return };
    let body = if draft.restoring {
        restore(k)
    } else {
        let (names, form) = (names(k, draft), form(s, k, draft));
        if crate::shell::is_phone(s) {
            col().w_full().gap(12.0).child(names.w_full()).child(crate::ui::divider(k)).child(form.w_full())
        } else {
            row().w_full().gap(16.0).items_start().child(names).child(form)
        }
    };
    Dialog::new("feed-manager", i18n::display("view.feed.columns.manage"))
        .open(true)
        .width(620.0)
        .fit()
        .child(crate::ui::dialog_body("feed-manager-body", body))
        .on_close(close)
        .build(k, layer);
}

fn restore(k: &Kit) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(
            text(i18n::display("view.feed.columns.restore_preset_title"))
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(
            text(i18n::display("view.feed.columns.restore_preset_description"))
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new(i18n::display("view.feed.columns.restore_preset_confirm"))
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut State| edit(s, Draft::restore))
                        .build(k)
                        .key("feed-restore-confirm"),
                )
                .child(
                    Button::new(i18n::display("common.actions.cancel"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut State| edit(s, |draft| draft.restoring = false))
                        .build(k)
                        .key("feed-restore-cancel"),
                ),
        )
}

/// The left side: the columns, and the ways to change which there are.
fn names(k: &Kit, draft: &Draft) -> El {
    let mut list = col().w(200.0).gap(2.0);
    for column in &draft.columns {
        let id = column.id.clone();
        let chosen = column.id == draft.selected;
        let (who, _, types) = describe(column);
        let selected = id.clone();
        let mut line = row()
            .key(format!("feed-manage-{id}"))
            .role("button")
            .label(column.shown_title())
            .w_full()
            .px(8.0)
            .py(4.0)
            .gap(4.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| edit(s, |draft| draft.select(selected.clone())))
            .child(
                col()
                    .grow(1.0)
                    .w(0.0)
                    .child(text(column.shown_title()).font(k.ty.ui).color(k.c.text_base).truncate())
                    .child(
                        text(format!("{who} · {types}"))
                            .font(k.ty.small)
                            .color(k.c.text_faint)
                            .truncate(),
                    ),
            )
            .child(
                IconButton::new(&icons::TRASH2)
                    .variant(IconButtonVariant::GhostMuted)
                    .label(i18n::display("common.actions.delete"))
                    .help(i18n::display("common.actions.delete"))
                    .on_press(move |s: &mut State| edit(s, |draft| draft.remove(&id)))
                    .build(k)
                    .key(format!("feed-remove-{}", column.id)),
            );
        if chosen {
            line = line.fill(k.c.hover);
        }
        list = list.child(line);
    }
    let below = col().w_full().pt(8.0).gap(6.0).child(
        Button::new(i18n::display("view.feed.columns.add"))
            .variant(ButtonVariant::Neutral)
            .icon(&icons::PLUS)
            .disabled(draft.columns.len() >= MAX_COLUMNS)
            .on_press(|s: &mut State| {
                let title = i18n::display("view.feed.columns.new_column");
                edit(s, |draft| draft.add(format!("column-{}", now_ms()), &title));
            })
            .build(k)
            .key("feed-column-add"),
    )
    .child(
        Button::new(i18n::display("view.feed.columns.restore_preset"))
            .variant(ButtonVariant::Neutral)
            .icon(&icons::ROTATE_CCW)
            .on_press(|s: &mut State| edit(s, |draft| draft.restoring = true))
            .build(k)
            .key("feed-column-restore"),
    );
    list.child(below)
}

fn heading(k: &Kit, key: &str) -> El {
    text(i18n::display(key)).font(k.ty.small_medium).color(k.c.text_faint).pt(8.0)
}

/// The right side: the chosen column's name, people and types.
fn form(s: &State, k: &Kit, draft: &Draft) -> El {
    let form = col().grow(1.0).w(0.0).gap(4.0);
    let Some(column) = draft.columns.iter().find(|column| column.id == draft.selected) else {
        return form;
    };
    let groups = group_options(&s.store.favorites);
    let first: Vec<String> = groups.first().map(|(key, _)| key.clone()).into_iter().collect();
    let title = TextInput::new(&draft.title)
        .label(i18n::display("view.feed.columns.title"))
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.feed.manager.get_or_insert_with(Draft::default).title
        })
        .on_change(|s: &mut State, _tx| {
            edit(s, |draft| {
                let title = draft.title.text.clone();
                if let Some(column) = draft.current() {
                    column.title = title;
                }
            });
        })
        .build(k)
        .key("feed-column-title");
    let chips = || row().w_full().gap(6.0).flex_wrap();

    let chosen = feedcolumns::scope_select_value(&column.config.friend_scope);
    let mut who = chips();
    for (value, label) in [
        ("all", "view.feed.columns.all_friends"),
        ("favorites-all", "view.feed.columns.all_favorites"),
        ("favorites-selected", "view.feed.columns.selected_favorites"),
    ] {
        let first = first.clone();
        let key = format!("feed-scope-{value}");
        let on = value == chosen;
        who = who.child(ui::chip(k, &key, &i18n::display(label), on, move |s, _| {
            scope(s, |scope| {
                scope.kind = if value == "all" { "all" } else { "favorites" }.to_owned();
                scope.group_keys = match value {
                    "all" => None,
                    "favorites-all" => Some(GroupSelection::All),
                    _ => Some(GroupSelection::Groups(first.clone())),
                };
            });
        }));
    }
    let mut out = form
        .child(heading(k, "view.feed.columns.title"))
        .child(title)
        .child(heading(k, "view.feed.columns.scope"))
        .child(who);
    if let Some(GroupSelection::Groups(keys)) = &column.config.friend_scope.group_keys {
        if chosen == "favorites-selected" {
            out = out.child(heading(k, "view.feed.columns.favorite_groups"));
            out = out.child(checks(k, "feed-group", &groups, keys, false));
        }
    }

    let excluded = feedcolumns::excluded_select_value(&column.config.friend_scope);
    let mut without = chips();
    for (value, label) in [
        ("exclude-none", "view.feed.columns.exclude_none"),
        ("exclude-all", "view.feed.columns.exclude_all_favorites"),
        ("exclude-selected", "view.feed.columns.exclude_selected_favorites"),
    ] {
        let first = first.clone();
        let key = format!("feed-{value}");
        let on = value == excluded;
        without = without.child(ui::chip(k, &key, &i18n::display(label), on, move |s, _| {
            scope(s, |scope| {
                scope.excluded_favorite_group_keys = match value {
                    "exclude-none" => None,
                    "exclude-all" => Some(GroupSelection::All),
                    _ => Some(GroupSelection::Groups(first.clone())),
                };
            });
        }));
    }
    out = out.child(heading(k, "view.feed.columns.exclude_favorites")).child(without);
    if let Some(GroupSelection::Groups(keys)) =
        &column.config.friend_scope.excluded_favorite_group_keys
    {
        out = out.child(heading(k, "view.feed.columns.excluded_favorite_groups"));
        out = out.child(checks(k, "feed-without", &groups, keys, true));
    }

    let mut types = chips();
    for kind in Kind::ALL {
        let on = column.config.feed_types.iter().any(|value| value == kind.key());
        let key = format!("feed-column-type-{}", kind.key());
        types = types.child(ui::chip(k, &key, &kind.label(), on, move |s, _| {
            edit(s, |draft| {
                if let Some(column) = draft.current() {
                    let value = kind.key().to_owned();
                    let next = feedcolumns::toggle_value(&column.config.feed_types, &value);
                    // A column with no types would never show anything.
                    if !next.is_empty() {
                        column.config.feed_types = next;
                    }
                }
            });
        }));
    }
    out.child(heading(k, "view.feed.columns.types")).child(types)
}

fn checks(
    k: &Kit,
    key: &str,
    groups: &[(String, String)],
    chosen: &[String],
    excluded: bool,
) -> El {
    let mut out = col().w_full().gap(4.0);
    for (group, label) in groups {
        let value = group.clone();
        out = out.child(
            Checkbox::new(chosen.contains(group))
                .label(label.clone())
                .on_toggle(move |s: &mut State| {
                    scope(s, |scope| {
                        let slot = if excluded {
                            &mut scope.excluded_favorite_group_keys
                        } else {
                            &mut scope.group_keys
                        };
                        if let Some(GroupSelection::Groups(keys)) = slot {
                            *keys = feedcolumns::toggle_value(keys, &value);
                        }
                    });
                })
                .build(k)
                .key(format!("{key}-{group}")),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_column_is_not_removed_without_asking() {
        let mut draft = Draft::new(feedcolumns::default_config(), None);
        let ids: Vec<String> = draft.columns.iter().map(|column| column.id.clone()).collect();
        for id in &ids {
            draft.remove(id);
        }
        assert_eq!(draft.columns.len(), 1);
        assert!(draft.restoring);
    }
}
