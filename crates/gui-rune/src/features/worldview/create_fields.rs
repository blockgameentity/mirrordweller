//! The fields of the new-instance dialog.

use rune::{El, col, row};
use rune_kit::{Checkbox, Kit, TextArea};

use super::create::change;
use super::create_model::{ACCESS_TYPES, Form, REGIONS};
use super::create_view::{form, word};
use super::widgets::{caption, input, note, select, small, tipped};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

/// Most languages or vibes one room takes.
const PICKS: usize = 3;

/// Who may come in and where the room runs: the two answers everyone gives.
pub(super) fn place(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    col()
        .key("create-place")
        .w_full()
        .gap(10.0)
        .child(access(s, k, layer, draft))
        .child(region(k, draft))
}

fn access(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let options = ACCESS_TYPES
        .iter()
        .map(|(value, key)| ((*value).to_owned(), word(&format!("access_type_{key}"))))
        .collect();
    select(s, k, layer, "create-access", &word("access_type"), &draft.access, options, |s, value| {
        change(s, |form| form.access = value.to_owned());
    })
}

/// The four regions side by side, each with its flag.
fn region(k: &Kit, draft: &Form) -> El {
    let chips = REGIONS.iter().map(|(value, name)| {
        let flag = crate::ui::flags::region_picture(k, name);
        let label = word(&format!("region_{name}"));
        crate::ui::chip_with(k, &format!("create-region-{name}"), flag, &label, draft.region == *value, |s, _| {
            change(s, |form| form.region = (*value).to_owned());
        })
    });
    let chips = row().w_full().gap(6.0).flex_wrap().children(chips);
    col().w_full().gap(4.0).child(caption(k, &word("region"))).child(chips)
}

pub(super) fn group(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let mut block = col().w_full().gap(10.0);
    if draft.groups.is_empty() {
        block = block.child(input(k, "create-group-id", &word("group_id"), &draft.group_id, |s| {
            &mut form(s).group_id
        }));
    } else {
        let mut options: Vec<(String, String)> = draft.groups.clone();
        let chosen = draft.group_id.text.clone();
        if !chosen.is_empty() && options.iter().all(|(id, _)| *id != chosen) {
            options.insert(0, (chosen.clone(), chosen.clone()));
        }
        block = block.child(select(s, k, layer, "create-group", &word("group"), &chosen, options, |s, value| {
            change(s, |form| form.group_id = rune::TextEdit::new(value.to_owned()));
        }));
    }
    let options = ["public", "plus", "members"]
        .iter()
        .map(|value| ((*value).to_owned(), word(&format!("group_access_type_{value}"))))
        .collect();
    block = block.child(select(
        s,
        k,
        layer,
        "create-group-access",
        &word("group_access_type"),
        &draft.group_access,
        options,
        |s, value| change(s, |form| form.group_access = value.to_owned()),
    ));
    block.child(check(k, "create-age-gate", &i18n::display("dialog.world.label.age_gate"), draft.age_gate, |s| {
        change(s, |form| form.age_gate = !form.age_gate);
    }))
}

pub(super) fn check(k: &Kit, key: &str, label: &str, on: bool, toggle: fn(&mut State)) -> El {
    Checkbox::new(on).label(label.to_owned()).on_toggle(toggle).build(k).key(key.to_owned())
}

/// Chips of which at most `limit` are on.
fn picks(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    name: &str,
    (options, chosen): (Vec<(String, String)>, &[String]),
    limit: usize,
    list: fn(&mut Form) -> &mut Vec<String>,
) -> El {
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for (value, label) in options {
        let on = chosen.contains(&value);
        let key = format!("{name}-{value}");
        let original = s.features.worldview.rooms.originals.get(&value).cloned();
        let chip = crate::ui::chip(k, &key, &label, on, move |s, _| {
            change(s, |form| {
                let list = list(form);
                match list.iter().position(|it| *it == value) {
                    Some(at) => {
                        list.remove(at);
                    }
                    None if list.len() < limit => list.push(value.clone()),
                    None => {}
                }
            });
        });
        chips = chips.child(match original {
            Some(original) => tipped(s, k, layer, &key, chip, &original),
            None => chip,
        });
    }
    chips
}


/// One of VRChat's categories; the first stands until another is picked.
fn categories(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let options = s.features.worldview.rooms.categories.clone();
    let chosen = options.iter().find(|(id, _)| *id == draft.category).or_else(|| options.first());
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for (value, label) in &options {
        let key = format!("create-category-{value}");
        let original = s.features.worldview.rooms.originals.get(value);
        let on = chosen.is_some_and(|(id, _)| id == value);
        let value = value.clone();
        let chip = crate::ui::chip(k, &key, label, on, move |s, _| {
            change(s, |form| form.category = value.clone());
        });
        chips = chips.child(match original {
            Some(original) => tipped(s, k, layer, &key, chip, original),
            None => chip,
        });
    }
    chips
}

/// The chosen languages, and a list to add from while there is room.
fn languages(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let label = i18n::t("ui.worldview.languages_pick", "Languages (up to 3)");
    let offered = crate::trust::fallback_language_options();
    let chosen = (draft.languages.as_slice(), offered.as_slice(), PICKS);
    let picker = crate::ui::language_picker(s, k, layer, "create-language", chosen, |s, act| {
        change(s, |form| act(&mut form.languages));
    });
    col().w_full().gap(4.0).child(caption(k, &label)).child(picker)
}

/// The names kept for next time, and a way to keep this one.
fn presets(k: &Kit, draft: &Form) -> Option<El> {
    let name = draft.display_name.text.trim();
    let mut line = row().key("create-presets").w_full().gap(4.0).flex_wrap().items_center();
    for (at, preset) in draft.presets.iter().enumerate() {
        let (used, gone) = (preset.clone(), preset.clone());
        let forget = i18n::display("common.actions.delete");
        line = line
            .child(ui::chip(k, &format!("preset-{at}"), preset, preset == name, move |s, _| {
                change(s, |form| form.display_name = rune::TextEdit::new(used.clone()));
            }))
            .child(ui::icon_button(
                k,
                format!("preset-remove-{at}"),
                &icons::X,
                &i18n::labelled(&forget, preset),
                false,
                move |s, _| change(s, |form| form.presets.retain(|it| *it != gone)),
            ));
    }
    let new = !name.is_empty() && !draft.presets.iter().any(|it| it == name);
    if new {
        let label = i18n::t("ui.worldview.save_preset", "Save as preset");
        line = line.child(small(k, "preset-add", label, |s, _| change(s, Form::add_preset)));
    }
    (new || !draft.presets.is_empty()).then_some(line)
}

pub(super) fn name(k: &Kit, draft: &Form) -> El {
    col()
        .key("create-naming")
        .w_full()
        .gap(6.0)
        .child(input(k, "create-name", &word("display_name"), &draft.display_name, |s| {
            &mut form(s).display_name
        }))
        .children(presets(k, draft))
}

/// What the list of open rooms tells about this one. Folded away until it is wanted.
pub(super) fn about(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let rooms = &s.features.worldview.rooms;
    let title = i18n::t("ui.worldview.create_details", "Description, languages and vibes");
    let open = draft.details;
    let block = col().key("create-about").w_full().gap(10.0).child(
        row()
            .key("create-details")
            .role("button")
            .label(title.clone())
            .w_full()
            .py(6.0)
            .gap(6.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(|s: &mut State| form(s).details = !form(s).details)
            .child(ui::motion::chevron(open, 14.0, k.c.icon_faint))
            .child(rune::text(title).font(k.ty.ui_medium).color(k.c.text_base)),
    );
    if !open {
        return block;
    }
    let count = draft.description.text.chars().count();
    let mut block = block.child(
        col()
            .key("create-describing")
            .w_full()
            .gap(4.0)
            .child(caption(k, &format!("{} ({count}/256)", word("description"))))
            .child(
                TextArea::new(&draft.description)
                    .label(word("description"))
                    .rows(3)
                    .on_edit(|s| &mut form(s).description)
                    .build(k)
                    .key("create-description")
                    .w_full(),
            ),
    );
    if !rooms.categories.is_empty() {
        block = block
            .child(caption(k, &word("category")).key("create-category"))
            .child(categories(s, k, layer, draft).key("create-categories"));
    }
    block = block.child(languages(s, k, layer, draft).key("create-languages"));
    if !rooms.vibes.is_empty() {
        let vibes = (rooms.vibes.clone(), draft.vibes.as_slice());
        let vibes = picks(s, k, layer, "create-vibe", vibes, PICKS, |form| &mut form.vibes);
        block = block.child(
            col()
                .key("create-vibes")
                .w_full()
                .gap(4.0)
                .child(caption(k, &word("vibes")))
                .child(note(k, &word("vibes_hint")))
                .child(vibes),
        );
    }
    block
}
