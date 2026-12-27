//! Choosing languages: the chosen ones as chips, and a list with their flags to add from.

use std::rc::Rc;

use rune::{El, Tx, row, text};
use rune_kit::{
    Combobox, ComboboxOption, ComboboxState, ControlSize, IconButton, IconButtonVariant, Kit,
    Select, SelectAppearance,
};

use super::{language_name, language_picture};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Reaches the list being edited, and saves whatever changing it has to.
pub type Edit = fn(&mut State, &dyn Fn(&mut Vec<String>));

fn chip(k: &Kit, key: &str, code: &str, name: &str, edit: Edit) -> El {
    let gone = code.to_owned();
    row()
        .key(format!("{key}-{code}"))
        .h(28.0)
        .pl(10.0)
        .pr(2.0)
        .gap(6.0)
        .items_center()
        .radius(14.0)
        .fill(k.c.surface_raised)
        .children(language_picture(k, code))
        .child(text(name.to_owned()).font(k.ty.ui_compact).color(k.c.text_base))
        .child(
            IconButton::new(&icons::X)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label(i18n::t("ui.selfprofile.remove_language", "Remove {name}").replace("{name}", name))
                .help(i18n::display("common.actions.remove"))
                .on_press(move |s: &mut State| edit(s, &|list| list.retain(|it| *it != gone)))
                .build(k)
                .key(format!("{key}-remove-{code}")),
        )
}

/// A drop-down of the languages the app is translated to, each beside its flag.
pub struct LanguageSelect<'a> {
    pub key: &'a str,
    pub label: String,
    pub width: f32,
    pub current: &'a str,
    /// The state of its list, to draw and to change.
    pub list: &'a ComboboxState,
    pub reach: fn(&mut State) -> &mut ComboboxState,
}

impl LanguageSelect<'_> {
    pub fn build(
        self,
        k: &Kit,
        layer: &mut Vec<El>,
        choose: impl Fn(&mut State, &str, &mut Tx) + 'static,
    ) -> El {
        let options: Vec<ComboboxOption> = i18n::LANGUAGES
            .iter()
            .map(|(code, name)| ComboboxOption::new((*code).to_owned(), (*name).to_owned()))
            .collect();
        let name = i18n::LANGUAGES.iter().find(|(code, _)| *code == self.current).map(|(_, name)| *name);
        let mut field = Select::new::<&str>(format!("{}-value", self.key), &[])
            .current(name)
            .label(self.label.clone())
            .appearance(SelectAppearance::Field)
            .width(self.width);
        if let Some(flag) = language_picture(k, self.current) {
            field = field.leading(flag);
        }
        let kit = Rc::new(k.clone());
        Combobox::new(self.key.to_owned(), self.list, &options, self.reach)
            .label(self.label)
            .current(Some(self.current))
            .search_placeholder(i18n::display("common.actions.search"))
            .empty_message(i18n::display("dialog.user.empty.no_results"))
            .menu_width(self.width.max(180.0))
            .max_height(420.0)
            .trigger(field.trigger(k))
            .option_leading(move |option| language_picture(&kit, &option.id))
            .on_choose(choose)
            .build(k, layer)
    }
}

/// Up to `limit` languages of `offered`, which are `(code, name)`.
pub fn language_picker(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &str,
    (chosen, offered, limit): (&[String], &[(String, String)], usize),
    edit: Edit,
) -> El {
    let named = |code: &str| {
        offered.iter().find(|(known, _)| known == code).map_or_else(|| language_name(code), |(_, name)| name.clone())
    };
    let line = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .children(chosen.iter().map(|code| chip(k, key, code, &named(code), edit)));
    if chosen.len() >= limit {
        return line;
    }
    let options: Vec<ComboboxOption> = offered
        .iter()
        .filter(|(code, _)| !chosen.contains(code))
        .map(|(code, name)| ComboboxOption::new(code.clone(), name.clone()))
        .collect();
    let kit = Rc::new(k.clone());
    let picker = Combobox::new(key.to_owned(), &s.ui.languages, &options, |s: &mut State| &mut s.ui.languages)
        .label(i18n::display("dialog.user.action.select_language"))
        .placeholder(i18n::display("dialog.user.action.select_language"))
        .empty_message(i18n::display("dialog.user.empty.no_results"))
        .width(240.0)
        .max_height(240.0)
        .option_leading(move |option| language_picture(&kit, &option.id))
        .on_choose(move |s: &mut State, code: &str, _: &mut Tx| {
            edit(s, &|list| {
                if list.len() < limit && !list.iter().any(|known| known == code) {
                    list.push(code.to_owned());
                }
            });
        })
        .build(k, layer);
    line.child(picker)
}
