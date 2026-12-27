//! The profile editor's frame: opening, tabs, and leaving with unsaved changes.

use rune::{El, Tx, col, row};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner};

use super::state::{Details, Editor, Tab, Values};
use super::{account, badges, decor, details, host, model, pictures, settings, widgets};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{Confirm, chip};

pub(super) const NAME: &str = "selfprofile";

fn shut(s: &mut State) {
    s.features.selfprofile.editor.preview = None;
    if s.ui.is_open(NAME) {
        s.ui.open = None;
    }
}

/// Closes, asking first when something typed was not saved.
pub(super) fn close(s: &mut State) {
    if !s.features.selfprofile.dirty() {
        shut(s);
        return;
    }
    s.ui.confirm = Some(
        Confirm::new(
            i18n::t("ui.selfprofile.discard_title", "Discard changes?"),
            i18n::t("ui.selfprofile.discard_detail", "Your edits to the profile were not saved."),
            i18n::t("ui.selfprofile.discard", "Discard changes"),
            |s, _tx| {
                discard(s);
                shut(s);
            },
        )
        .danger(),
    );
}

/// Starts a fresh draft and asks for what the session does not carry. Edits
/// left behind by a switch to another dialog are kept instead.
fn opened(s: &mut State, _tx: &mut Tx) {
    let unsaved = s.features.selfprofile.dirty();
    // Offline nothing can be asked again, so what is held stays.
    if s.backend.is_online() && !unsaved {
        s.features.selfprofile.editor = Editor::default();
        s.features.selfprofile.load = Load::Idle;
        s.features.selfprofile.appearance = serde_json::Value::Null;
    }
    host::fetch_appearance(s);
    if let Some(tab) = s.features.selfprofile.wanted.take() {
        show(s, tab);
    }
    details::fetch_languages(s);
    if !unsaved {
        rebase(s);
    }
}

/// The profile endpoint answered, or failed: there is now something to edit.
pub(super) fn arrived(s: &mut State) {
    if !s.ui.is_open(NAME) || s.features.selfprofile.dirty() {
        return;
    }
    rebase(s);
}

/// Makes the draft match what the account holds.
pub(super) fn rebase(s: &mut State) {
    let user = host::me(s);
    let values = Values::of(&user);
    let editor = &mut s.features.selfprofile.editor;
    editor.details = Some(Details::of(&values));
    editor.saved = values;
    if editor.banner_color.hsv.is_none() {
        let color = model::banner_color(&user);
        editor.banner_color.set(if color.is_empty() { "#2cc968" } else { &color });
        editor.banner_editor = !color.is_empty();
    }
    if editor.gradient_top.hsv.is_none() {
        let pick = |key: &str, fallback: &str| {
            let color = model::text(&user, key).trim_start_matches('#');
            if color.len() == 6 { format!("#{color}") } else { fallback.to_owned() }
        };
        editor.gradient_top.set(&pick("backgroundGradientTop", "#5d3f86"));
        editor.gradient_bottom.set(&pick("backgroundGradientBottom", "#21385b"));
        editor.gradient_editor = model::text(&user, "backgroundType") == "gradient";
    }
}

fn discard(s: &mut State) {
    let saved = s.features.selfprofile.editor.saved.clone();
    let editor = &mut s.features.selfprofile.editor;
    editor.details = Some(Details::of(&saved));
    s.ui.languages.close();
}

pub(super) fn show(s: &mut State, tab: Tab) {
    s.features.selfprofile.editor.tab = tab;
    match tab {
        Tab::Pictures => pictures::fetch(s),
        Tab::Decorations => decor::fetch(s),
        Tab::Settings => settings::fetch(s),
        Tab::Account => account::fetch(s),
        Tab::Details | Tab::Background | Tab::Badges => {}
    }
}

fn tabs(s: &State, k: &Kit) -> El {
    let open = s.features.selfprofile.editor.tab;
    let all = [
        (Tab::Details, "details", i18n::display("dialog.avatar.info.sections.details")),
        (Tab::Pictures, "pictures", i18n::display("dialog.config_json.section_pictures")),
        (Tab::Decorations, "decorations", i18n::t("ui.selfprofile.decorations", "Decorations")),
        (Tab::Background, "background", i18n::display("dialog.inventory.background")),
        (Tab::Badges, "badges", i18n::t("ui.selfprofile.badges", "Badges")),
        (Tab::Settings, "settings", i18n::display("common.settings")),
        (Tab::Account, "account", i18n::t("ui.selfprofile.account", "Account")),
    ];
    let chips = all.into_iter().map(|(tab, key, label)| {
        chip(k, &format!("self-tab-{key}"), &label, tab == open, move |s, _tx| show(s, tab))
    });
    row().w_full().px(16.0).gap(4.0).flex_wrap().children(chips)
}

/// A spinner, or what went wrong with a way to try again.
pub(super) fn waiting(
    k: &Kit,
    load: &Load,
    retry: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    match load {
        Load::Failed(error) => col()
            .w_full()
            .gap(8.0)
            .py(12.0)
            .items_center()
            .child(rune::text(error.clone()).font(k.ty.ui).color(k.c.danger.fg).wrap())
            .child(
                Button::new(i18n::display("device_login.retry"))
                    .variant(ButtonVariant::Neutral)
                    .on_press_tx(retry)
                    .build(k)
                    .key("retry"),
            ),
        _ => col().w_full().py(32.0).items_center().child(Spinner::new().build(k).key("spin")),
    }
}

fn footer(s: &State, k: &Kit) -> El {
    let me = &s.features.selfprofile;
    let dirty = me.dirty();
    let buttons = row()
        .gap(8.0)
        .child(
            Button::new(i18n::t("ui.selfprofile.discard", "Discard changes"))
                .variant(ButtonVariant::Neutral)
                .disabled(!dirty || me.busy)
                .on_press(discard)
                .build(k)
                .key("profile-discard"),
        )
        .child(
            Button::new(i18n::t("ui.selfprofile.save", "Save changes"))
                .variant(ButtonVariant::Submit)
                .disabled(!dirty || me.busy)
                .on_press_tx(details::save)
                .build(k)
                .key("profile-save"),
        );
    widgets::footer(k, buttons)
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let tab = s.features.selfprofile.editor.tab;
    // Popovers go above the dialog, so they are collected apart.
    let mut over = Vec::new();
    let content = match tab {
        Tab::Details => details::view(s, k, &mut over),
        Tab::Pictures => pictures::view(s, k),
        Tab::Decorations => decor::decorations(s, k),
        Tab::Background => decor::background(s, k),
        Tab::Badges => badges::view(s, k),
        Tab::Settings => settings::view(s, k),
        Tab::Account => account::view(s, k),
    };
    let scroll = col()
        .key(format!("editor-scroll-{tab:?}"))
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .px(16.0)
        .py(12.0)
        .gap(12.0)
        .child(content);
    let body = col()
        .key("editor-body")
        .w_full()
        .shrink()
        .min_h(0.0)
        .gap(0.0)
        .on_mount(opened)
        .child(tabs(s, k))
        // The same height on every tab, or the tabs would move under the pointer.
        .child(
            col()
                .w_full()
                .h(590.0)
                .shrink()
                .min_h(0.0)
                .child(scroll)
                .children((tab == Tab::Details).then(|| footer(s, k))),
        );

    Dialog::new("selfprofile-editor", i18n::display("dialog.user.actions.edit_profile"))
        .open(true)
        .width(580.0)
        .fit()
        .click_outside(false)
        .child(body)
        .on_close(close)
        .build(k, layer);
    layer.extend(over);
    badges::preview(s, k, layer);
}

