//! The page of saved group collections.

use rune::{col, el, row, text, El, ScrollSpec, TextEdit};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, IconButtonVariant, Kit, TextInput};
use serde_json::Value;

use super::saved::{self, Collection, Saved};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{empty, filter_bar, icons, loading, page};

fn say(key: &str) -> String {
    i18n::display(key)
}

fn new_button(k: &Kit, variant: ButtonVariant, key: &str) -> El {
    Button::new(say("saved_group_favorites.new_collection"))
        .variant(variant)
        .icon(&icons::PLUS)
        .on_press(|s: &mut State| {
            s.features.favorites.saved.naming = Some(TextEdit::default());
        })
        .build(k)
        .key(key.to_owned())
}

/// Beside the page's title.
pub fn actions(s: &State, k: &Kit) -> Vec<El> {
    let busy = matches!(s.features.favorites.saved.load, Load::Loading);
    vec![crate::ui::refresh_button(k, "saved-refresh", busy, |s: &mut State, _| {
        s.features.favorites.saved.groups.clear();
        saved::load(s);
    })]
}

pub fn view(s: &State, k: &Kit, _layer: &mut Vec<El>) -> El {
    let saved = &s.features.favorites.saved;
    let mut search = TextInput::new(&saved.search)
        .placeholder(say("common.actions.search"))
        .width(Some(180.0))
        .leading_icon(&icons::SEARCH);
    if !saved.search.text.is_empty() {
        search = search.clear_button();
    }
    let search = search
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.favorites.saved.search })
        .build(k)
        .key("saved-search");
    let bar = filter_bar([search]);
    let body = match &saved.load {
        Load::Ready if saved.collections.is_empty() => el().w_full().h_full().child(empty(
            k,
            &icons::BOXES,
            &say("saved_group_favorites.empty_collections"),
            &say("saved_group_favorites.description"),
            Some(new_button(k, ButtonVariant::Contrast, "saved-first")),
        )),
        Load::Ready => row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(rail(k, saved))
            .child(groups(s, k, saved)),
        load => loading(k, load, |s: &mut State, _| saved::load(s)).unwrap_or_else(el),
    };
    // Without a collection there is nothing to search.
    let bare = matches!(saved.load, Load::Ready) && saved.collections.is_empty();
    page("favorite-groups", (!bare).then_some(bar), body)
}

fn rail(k: &Kit, saved: &Saved) -> El {
    let shown = saved.current().map(|it| it.id.clone());
    let mut list = col().w_full().gap(2.0).px(8.0).pb(12.0).child(
        text(say("saved_group_favorites.title"))
            .font(k.ty.small_medium)
            .color(k.c.text_faint)
            .px(8.0),
    );
    for collection in &saved.collections {
        let on = shown.as_ref() == Some(&collection.id);
        list = list.child(entry(k, collection, on));
    }
    list = list.child(new_button(k, ButtonVariant::Neutral, "saved-new"));
    col().w(210.0).h_full().min_h(0.0).shrink().scroll(ScrollSpec::default()).child(list)
}

fn entry(k: &Kit, collection: &Collection, on: bool) -> El {
    let (id, gone) = (collection.id.clone(), collection.id.clone());
    let delete = IconButton::new(&icons::TRASH2)
        .variant(IconButtonVariant::GhostMuted)
        .label(say("common.actions.delete"))
        .help(say("common.actions.delete"))
        .on_press(move |s: &mut State| saved::ask_delete(s, &gone))
        .build(k)
        .key(format!("saved-delete-{}", collection.id));
    row()
        .key(format!("saved-{}", collection.id))
        .role("button")
        .label(collection.name.clone())
        .w_full()
        .h(32.0)
        .pl(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| saved::select(s, &id))
        .child(
            text(collection.name.clone())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .truncate()
                .grow(1.0),
        )
        .child(
            text(collection.group_ids.len().to_string())
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(delete)
}

fn groups(s: &State, k: &Kit, saved: &Saved) -> El {
    let query = saved.search.text.trim().to_lowercase();
    let ids: Vec<&String> = saved
        .current()
        .map(|collection| collection.group_ids.iter().collect())
        .unwrap_or_default();
    let total = ids.len();
    let shown: Vec<&String> = ids
        .into_iter()
        .filter(|id| {
            let name = saved.groups.get(*id).and_then(|group| group["name"].as_str());
            query.is_empty()
                || id.to_lowercase().contains(&query)
                || name.is_some_and(|name| name.to_lowercase().contains(&query))
        })
        .collect();
    let main = col().grow(1.0).h_full().min_w(0.0).min_h(0.0).pr(12.0);
    if shown.is_empty() {
        let (title, detail) = if total == 0 {
            (say("saved_group_favorites.empty_group"), say("saved_group_favorites.description"))
        } else {
            (
                say("common.no_matching_records"),
                say("view.favorite.label.try_a_different_search_term"),
            )
        };
        return main.child(empty(k, &icons::BOXES, &title, &detail, None));
    }
    let mut list = col().w_full().gap(2.0).px(8.0).pb(16.0);
    for id in shown {
        list = list.child(card(s, k, id, saved.groups.get(id).unwrap_or(&Value::Null)));
    }
    main.child(
        col()
            .key("saved-groups")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

fn card(s: &State, k: &Kit, id: &str, group: &Value) -> El {
    let text_of = |key: &str| group[key].as_str().unwrap_or_default().to_owned();
    let name = Some(text_of("name")).filter(|it| !it.is_empty()).unwrap_or_else(|| id.to_owned());
    let icon_url = text_of("iconUrl");
    let face = el().size(40.0, 40.0).radius(8.0).shrink();
    let face = match s.ui.images.get(&s.backend, &icon_url, 40.0) {
        Some(pixels) => crate::ui::sign(k, face.clip_rounded(8.0), &pixels),
        None => face.fill(k.c.surface_raised),
    };
    let mut words = col().gap(1.0).grow(1.0).min_w(0.0).child(
        text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate(),
    );
    if let Some(members) = group["memberCount"].as_u64() {
        let line = i18n::display_with(
            "host.tools_dialogs.group_moderation.member_count",
            &[("count", &members.to_string())],
        );
        words = words.child(text(line).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    let gone = id.to_owned();
    let remove = Button::new(say("saved_group_favorites.remove"))
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut State| saved::remove(s, &gone))
        .build(k)
        .key(format!("saved-remove-{id}"))
        .shrink();
    let (opened, title) = (id.to_owned(), name.clone());
    row()
        .key(format!("saved-group-{id}"))
        .role("button")
        .label(name)
        .w_full()
        .h(56.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            let kind = crate::entitydialog::Kind::Group;
            crate::shell::inspect(s, kind, &opened, &title, tx);
        })
        .child(face)
        .child(words)
        .child(remove)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(naming) = &s.features.favorites.saved.naming else { return };
    let field = TextInput::new(naming)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit {
            s.features.favorites.saved.naming.get_or_insert_with(TextEdit::default)
        })
        .on_submit(|s: &mut State, _| saved::submit_new(s))
        .build(k)
        .key("saved-name");
    let buttons = row()
        .justify_end()
        .gap(8.0)
        .child(
            Button::new(say("common.actions.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k),
        )
        .child(
            Button::new(say("view.my_avatars.action.add"))
                .variant(ButtonVariant::Contrast)
                .on_press(saved::submit_new)
                .build(k)
                .key("saved-create"),
        );
    Dialog::new("saved-collection", say("saved_group_favorites.new_collection"))
        .open(true)
        .width(400.0)
        .fit()
        .child(col().px(16.0).py(16.0).gap(12.0).child(field).child(buttons))
        .on_close(close)
        .build(k, layer);
}

fn close(s: &mut State) {
    s.features.favorites.saved.naming = None;
}
