//! The search bar: words, people, worlds, dates and how results are laid out.

use rune::{Align, El, Key, Side, TextEdit, col, el, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Popover,
    SegmentedControl, TextInput};

use super::load;
use super::state::Mode;
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui::{self, icons};

const SUGGEST: &str = "media-suggest";
const DATES: &str = "media-dates";
pub const PEOPLE_LIMIT: usize = 30;
pub const WORLD_LIMIT: usize = 20;

#[derive(Clone, Copy)]
pub enum Kind {
    Person,
    World,
}

pub fn add(s: &mut State, kind: Kind, id: &str) {
    let search = &mut s.features.media.search;
    let list = match kind {
        Kind::Person => &mut search.scope.people,
        Kind::World => &mut search.scope.worlds,
    };
    if !list.iter().any(|each| each == id) {
        list.push(id.to_owned());
    }
    search.draft = Default::default();
    s.ui.open = None;
    load::search(s);
}

pub fn submit(s: &mut State) {
    let search = &mut s.features.media.search;
    search.scope.text = search.draft.text.trim().to_owned();
    search.draft = Default::default();
    s.ui.open = None;
    load::search(s);
}

/// Leaves the search and returns to the folders.
pub fn clear(s: &mut State) {
    let search = &mut s.features.media.search;
    search.scope = Default::default();
    search.draft = Default::default();
    load::search(s);
}

fn facet_name(s: &State, kind: Kind, id: &str) -> String {
    let library = &s.features.media.library;
    let list = match kind {
        Kind::Person => &library.people,
        Kind::World => &library.worlds,
    };
    list.iter()
        .find(|facet| facet.id == id)
        .map_or_else(|| id.to_owned(), |facet| facet.name.clone())
}

fn input(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let field = TextInput::new(&s.features.media.search.draft)
        .placeholder(display("dialog.screenshot_metadata.search_placeholder"))
        .label(display("dialog.screenshot_metadata.search_label"))
        .leading_icon(&icons::SEARCH)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.media.search.draft })
        .on_submit(|s: &mut State, _| submit(s))
        .on_change(|s: &mut State, _| s.features.media.search.suggesting = true)
        .build(k)
        .key("media-search")
        .w_full();
    let more = display("common.actions.more_actions");
    let trigger = IconButton::new(&icons::CHEVRON_DOWN)
        .label(more.clone())
        .help(more)
        .variant(IconButtonVariant::Ghost)
        .on_press(|s: &mut State| s.ui.toggle(SUGGEST))
        .build(k);
    // While typing, the list sits under the field and leaves it the keyboard.
    let search = &s.features.media.search;
    if search.suggesting && !search.draft.text.trim().is_empty() && !s.ui.is_open(SUGGEST) {
        let list = col().padding(4.0).child(super::suggest::suggestions(s, k, false));
        let surface = crate::ui::floating(k, list, k.radius.lg).preserve_focus_on_press(true);
        layer.push(surface.anchored_fit("media-search", Side::Bottom, Align::Start, 4.0));
    }
    let drop = if s.ui.is_open(SUGGEST) {
        Popover::new(SUGGEST)
            .label(display("dialog.screenshot_metadata.search_label"))
            .trigger(trigger)
            .open(true)
            .padding(4.0)
            .child(super::suggest::suggestions(s, k, true))
            .on_close(|s: &mut State| s.ui.open = None)
            .build(k, layer)
    } else {
        trigger
    };
    row()
        .gap(2.0)
        .items_center()
        .grow(1.0)
        .min_w(160.0)
        .max_w(if ui::phone() { f32::INFINITY } else { 420.0 })
        .on_focus_within_change(|s: &mut State, within, _| focused(s, within))
        .on_key(|s: &mut State, event, _| {
            let search = &mut s.features.media.search;
            let hide = event.key == Key::Escape && search.suggesting;
            search.suggesting &= !hide;
            hide
        })
        .child(field.grow(1.0))
        .child(drop)
}

/// Hides the list once the field is left. Pressing a suggestion does not leave
/// it: the list keeps the field focused.
fn focused(s: &mut State, within: bool) {
    s.features.media.search.suggesting &= within;
}

fn dates(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let scope = &s.features.media.search.scope;
    let title = i18n::t("ui.media.dates", "Dates");
    let label = match (scope.date_from.is_empty(), scope.date_to.is_empty()) {
        (true, true) => title.clone(),
        _ => format!("{} \u{2013} {}", scope.date_from, scope.date_to),
    };
    let toggle = |s: &mut State| {
        let search = &mut s.features.media.search;
        search.date_from = TextEdit::new(search.scope.date_from.clone());
        search.date_to = TextEdit::new(search.scope.date_to.clone());
        s.ui.toggle(DATES);
    };
    // The words come back once there are dates to show.
    let trigger = if crate::ui::phone() && label == title {
        crate::ui::icon_button(k, DATES, &icons::CALENDAR, &title, false, move |s, _| toggle(s))
    } else {
        Button::new(label)
            .icon(&icons::CALENDAR)
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(toggle)
            .build(k)
            .key(DATES)
    };
    if !s.ui.is_open(DATES) {
        return trigger;
    }
    let search = &s.features.media.search;
    let field = |edit: &TextEdit, name: &str, get: fn(&mut State) -> &mut TextEdit| {
        TextInput::new(edit)
            .placeholder("YYYY-MM-DD")
            .label(name.to_owned())
            .on_edit(get)
            .on_submit(|s: &mut State, _| apply_dates(s))
            .build(k)
            .w(150.0)
    };
    let panel = col()
        .gap(8.0)
        .child(field(&search.date_from, &i18n::t("ui.dates.from", "From"), |s| &mut s.features.media.search.date_from))
        .child(field(&search.date_to, &i18n::t("ui.dates.to", "To"), |s| &mut s.features.media.search.date_to))
        .child(
            row()
                .gap(6.0)
                .child(spacer())
                .child(
                    Button::new(display("common.actions.clear"))
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State| {
                            s.features.media.search.date_from = Default::default();
                            s.features.media.search.date_to = Default::default();
                            apply_dates(s);
                        })
                        .build(k),
                )
                .child(
                    Button::new(display("common.actions.confirm"))
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(apply_dates)
                        .build(k),
                ),
        );
    Popover::new(DATES)
        .label(title)
        .trigger(trigger)
        .open(true)
        .padding(12.0)
        .child(panel)
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

/// Takes the typed dates; one that is not a date is dropped.
fn apply_dates(s: &mut State) {
    let search = &mut s.features.media.search;
    let read = |edit: &TextEdit| {
        let value = edit.text.trim();
        super::model::day_start_ms(value, 0).map(|_| value.to_owned()).unwrap_or_default()
    };
    search.scope.date_from = read(&search.date_from);
    search.scope.date_to = read(&search.date_to);
    s.ui.open = None;
    load::search(s);
}

fn token(k: &Kit, key: String, label: String, remove: impl Fn(&mut State) + 'static) -> El {
    Button::new(label)
        .icon(&icons::X)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(remove)
        .build(k)
        .key(key)
}

fn chips(s: &State, k: &Kit) -> Option<El> {
    let search = &s.features.media.search;
    if search.scope.is_empty() {
        return None;
    }
    let scope = &search.scope;
    let mut line = row().w_full().px(crate::ui::edge()).pb(8.0).gap(6.0).items_center().flex_wrap();
    if !scope.text.is_empty() {
        line = line.child(token(k, "token-text".into(), format!("\u{201c}{}\u{201d}", scope.text), |s| {
            s.features.media.search.scope.text.clear();
            load::search(s);
        }));
    }
    for (kind, ids) in [(Kind::Person, &scope.people), (Kind::World, &scope.worlds)] {
        for id in ids {
            let gone = id.clone();
            line = line.child(token(k, format!("token-{id}"), facet_name(s, kind, id), move |s| {
                let scope = &mut s.features.media.search.scope;
                scope.people.retain(|each| *each != gone);
                scope.worlds.retain(|each| *each != gone);
                load::search(s);
            }));
        }
    }
    if scope.people.len() > 1 {
        let labels = [
            display("dialog.screenshot_metadata.people_match_all"),
            display("dialog.screenshot_metadata.people_match_any"),
        ];
        let labels = [labels[0].as_str(), labels[1].as_str()];
        line = line.child(
            SegmentedControl::new(&labels, Some(usize::from(scope.any_person)))
                .label(display("dialog.screenshot_metadata.section_players"))
                .fit()
                .on_pick(|s: &mut State, at, _| {
                    s.features.media.search.scope.any_person = at == 1;
                    load::search(s);
                })
                .build(k),
        );
    }
    if s.features.media.library.mode == Mode::Results && !search.loading {
        line = line.child(
            text(super::pictures::counted("dialog.screenshot_metadata.result_count", search.found.len()))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
        if search.without_people > 0 && !scope.people.is_empty() {
            line = line.child(
                el()
                    .key("without-people")
                    .help(display("dialog.screenshot_metadata.without_people_hint"))
                    .child(
                        text(super::pictures::counted(
                            "dialog.screenshot_metadata.without_people",
                            search.without_people as usize,
                        ))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                    ),
            );
        }
    }
    Some(line.child(spacer()).child(
        Button::new(display("common.actions.clear"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(clear)
            .build(k)
            .key("media-search-clear"),
    ))
}

fn layout_picker(s: &State, k: &Kit) -> El {
    let labels = [
        display("dialog.screenshot_metadata.layout_grid"),
        display("dialog.screenshot_metadata.layout_list"),
    ];
    let labels = [labels[0].as_str(), labels[1].as_str()];
    SegmentedControl::new(&labels, Some(usize::from(s.features.media.search.list)))
        .label(labels.join(" / "))
        .fit()
        .on_pick(|s: &mut State, at, _| {
            s.features.media.search.list = at == 1;
            let value = if at == 1 { "list" } else { "grid" };
            load::save_config(s, load::LAYOUT_KEY, value.to_owned());
            super::refresh(s);
        })
        .build(k)
}

/// The bar above the pictures.
pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut line = vec![input(s, k, layer), dates(s, k, layer)];
    // On a phone the box takes the whole line.
    line.extend((!ui::phone()).then(spacer));
    if s.features.media.library.mode == Mode::Results {
        line.push(layout_picker(s, k));
    }
    let first = ui::filter_bar(line);
    col().key("media-bar").w_full().child(first).children(chips(s, k))
}
