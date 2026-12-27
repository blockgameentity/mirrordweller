//! The "add a frame" dialog, with its live preview.

use std::sync::Arc;

use rune::{El, ScrollSpec, SurfaceFit, TextEdit, col, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, Select, TextInput,
};
use vrcx_0_core::screenshots::ScreenshotShareFacts;

use super::print::{self, Content, OPTIONS_KEY, Options, People, Style};
use super::{grid, load, print_caption};
use crate::i18n::{display, display_with};
use crate::state::State;
use crate::ui::icons;

const NOTE_LIMIT: usize = 60;
const SEARCH_FROM: usize = 8;
const PREVIEW: f32 = 512.0;

#[derive(Debug, Clone)]
pub struct Open {
    pub paths: Vec<String>,
    pub facts: Arc<Vec<ScreenshotShareFacts>>,
    pub note: TextEdit,
    pub query: TextEdit,
    pub people: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default)]
pub struct Print {
    pub options: Options,
    pub open: Option<Open>,
}

pub fn open(s: &mut State, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    s.ui.open = None;
    s.features.media.print.open = Some(Open {
        paths: paths.clone(),
        facts: Arc::default(),
        note: TextEdit::default(),
        query: TextEdit::default(),
        people: None,
    });
    s.backend.blocking(
        "app__get_screenshot_share_facts",
        move |host| host.screenshots().share_facts(&paths),
        |s, result, _tx| match result {
            Ok(facts) => {
                if let Some(open) = &mut s.features.media.print.open {
                    open.facts = Arc::new(facts);
                }
            }
            Err(error) => s.ui.toasts.error(error.to_string()),
        },
    );
}

fn form(s: &mut State) -> Option<&mut Open> {
    s.features.media.print.open.as_mut()
}

fn content(open: &Open) -> Content {
    Content {
        note: open.note.text.chars().take(NOTE_LIMIT).collect(),
        people: open.people.clone(),
    }
}

/// Remembers the choices and closes the dialog.
fn finish(s: &mut State) -> Option<(Vec<String>, Content)> {
    let open = s.features.media.print.open.take()?;
    if let Ok(value) = serde_json::to_string(&s.features.media.print.options) {
        load::save_config(s, OPTIONS_KEY, value);
    }
    let content = content(&open);
    Some((open.paths, content))
}

fn names(open: &Open) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for name in open.facts.iter().flat_map(|fact| &fact.people) {
        if !out.contains(&name.as_str()) {
            out.push(name);
        }
    }
    out
}

fn toggle_name(s: &mut State, name: &str) {
    let Some(open) = form(s) else { return };
    let mut chosen = open
        .people
        .clone()
        .unwrap_or_else(|| names(open).iter().map(|each| (*each).to_owned()).collect());
    match chosen.iter().position(|each| each == name) {
        Some(at) => {
            chosen.remove(at);
        }
        None => chosen.push(name.to_owned()),
    }
    let order: Vec<String> = names(open).iter().map(|each| (*each).to_owned()).collect();
    open.people = Some(order.into_iter().filter(|each| chosen.contains(each)).collect());
}

fn head(k: &Kit, value: String) -> El {
    text(value).font(k.ty.small_medium).color(k.c.text_faint).pt(4.0)
}

fn small(k: &Kit, label: String, press: impl Fn(&mut State) + 'static) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(press)
        .build(k)
}

fn picker(k: &Kit, open: &Open) -> Vec<El> {
    let all = names(open);
    let chosen = |name: &str| {
        open.people.as_ref().is_none_or(|some| some.iter().any(|each| each == name))
    };
    let selected = all.iter().filter(|name| chosen(name)).count();
    let mut out = vec![
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(
                text(display_with(
                    "view.tools.screenshot_print.people_selected",
                    &[("count", &selected.to_string()), ("total", &all.len().to_string())],
                ))
                .font(k.ty.small)
                .color(k.c.text_muted),
            )
            .child(spacer())
            .child(small(k, display("view.tools.screenshot_print.people_all"), |s| {
                if let Some(open) = form(s) {
                    open.people = None;
                }
            }))
            .child(small(k, display("view.tools.screenshot_print.people_none"), |s| {
                if let Some(open) = form(s) {
                    open.people = Some(Vec::new());
                }
            })),
    ];
    if all.len() > SEARCH_FROM {
        out.push(
            TextInput::new(&open.query)
                .placeholder(display("view.tools.screenshot_print.people_search"))
                .label(display("view.tools.screenshot_print.people_search"))
                .leading_icon(&icons::SEARCH)
                .on_edit(|s: &mut State| -> &mut TextEdit { &mut form(s).expect("open").query })
                .build(k)
                .key("print-search")
                .w_full(),
        );
    }
    let needle = open.query.text.trim().to_lowercase();
    let mut list = col().key("print-names").w_full().max_h(140.0).gap(4.0).scroll(ScrollSpec::default());
    for name in all.iter().filter(|name| name.to_lowercase().contains(&needle)) {
        let each = (*name).to_owned();
        list = list.child(
            Checkbox::new(chosen(name))
                .label((*name).to_owned())
                .on_toggle(move |s: &mut State| toggle_name(s, &each))
                .build(k)
                .key(format!("print-name-{name}")),
        );
    }
    out.push(list);
    out.push(
        text(display("view.tools.screenshot_print.people_hint"))
            .font(crate::ui::small_print(k))
            .color(k.c.text_muted)
            .wrap(),
    );
    out
}

fn choice<T: Copy + PartialEq + 'static>(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    (id, title): (&'static str, String),
    values: &'static [(T, &'static str)],
    current: T,
    set: fn(&mut Options, T),
) -> El {
    let labels: Vec<String> = values
        .iter()
        .map(|(_, key)| display(&format!("view.tools.screenshot_print.{key}")))
        .collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let at = values.iter().position(|(value, _)| *value == current).unwrap_or(0);
    let picked = labels.clone();
    Select::new(id, &refs)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&refs))
        .appearance(rune_kit::SelectAppearance::Field)
        .label(title)
        .width(220.0)
        .current(Some(refs[at]))
        .open(s.ui.is_open(id))
        .on_toggle(move |s: &mut State| s.ui.toggle(id))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, name: &str, _| {
            s.ui.open = None;
            if let Some(at) = picked.iter().position(|label| label == name) {
                set(&mut s.features.media.print.options, values[at].0);
            }
        })
        .build(k, layer)
}

fn preview(s: &State, k: &Kit, open: &Open, options: &Options) -> El {
    let media = &s.features.media;
    let Some(fact) = open.facts.first() else {
        return col()
            .w(PREVIEW)
            .h(PREVIEW * 9.0 / 16.0)
            .center()
            .child(rune_kit::Spinner::new().build(k));
    };
    let stamp = media
        .grid
        .shown
        .iter()
        .find(|shot| shot.path == fact.path)
        .map_or(0, |shot| shot.modified_at);
    let look = media.pictures.thumb(&s.backend, &fact.path, stamp);
    col()
        .w(PREVIEW)
        .self_center()
        .border(1.0, k.c.border_muted)
        .child(grid::picture(k, look, PREVIEW, PREVIEW * 9.0 / 16.0, SurfaceFit::Fit))
        .child(print_caption::view(fact, options, &content(open), PREVIEW))
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(open) = &s.features.media.print.open else { return };
    let options = s.features.media.print.options;
    let style_title = display("view.tools.screenshot_print.style");
    let people_title = display("view.tools.screenshot_print.people");
    let style = choice(
        s,
        k,
        layer,
        ("print-style", style_title.clone()),
        &[(Style::Modern, "style_modern"), (Style::Classic, "style_classic")],
        options.style,
        |options, value| options.style = value,
    );
    let people = choice(
        s,
        k,
        layer,
        ("print-people", people_title.clone()),
        &[
            (People::Count, "people_count"),
            (People::Names, "people_names"),
            (People::Off, "people_off"),
        ],
        options.people,
        |options, value| options.people = value,
    );
    let note_title = display("view.tools.screenshot_print.note");
    let mut body = vec![
        preview(s, k, open, &options),
        head(k, style_title),
        style,
        head(k, note_title.clone()),
        TextInput::new(&open.note)
            .label(note_title)
            .placeholder(display("view.tools.screenshot_print.note_placeholder"))
            .on_edit(|s: &mut State| -> &mut TextEdit { &mut form(s).expect("open").note })
            .build(k)
            .key("print-note")
            .w_full(),
        head(k, people_title),
        people,
    ];
    if options.people == People::Names && !names(open).is_empty() {
        body.extend(picker(k, open));
    }
    for (label, on, set) in [
        (
            "view.tools.screenshot_print.player_count",
            options.player_count,
            (|s: &mut State| {
                let options = &mut s.features.media.print.options;
                options.player_count = !options.player_count;
            }) as fn(&mut State),
        ),
        ("view.tools.screenshot_print.stay", options.stay, |s| {
            let options = &mut s.features.media.print.options;
            options.stay = !options.stay;
        }),
    ] {
        body.push(Checkbox::new(on).label(display(label)).on_toggle(set).build(k).key(label));
    }
    let ready = !open.facts.is_empty();
    let single = open.paths.len() == 1;
    let mut buttons = row().w_full().gap(8.0).child(spacer()).child(
        Button::new(display("view.tools.screenshot_print.save"))
            .icon(&icons::FOLDER)
            .variant(if single { ButtonVariant::Neutral } else { ButtonVariant::Contrast })
            .disabled(!ready)
            .on_press_tx(|s: &mut State, tx| {
                if let Some((paths, content)) = finish(s) {
                    print::save(s, paths, content, tx);
                }
            })
            .build(k),
    );
    if single {
        buttons = buttons.child(
            Button::new(display("view.tools.screenshot_print.copy"))
                .icon(&icons::COPY)
                .variant(ButtonVariant::Contrast)
                .disabled(!ready)
                .on_press(|s: &mut State| {
                    if let Some((mut paths, content)) = finish(s) {
                        print::copy_with(s, paths.remove(0), content);
                    }
                })
                .build(k),
        );
    }
    body.push(buttons);
    let title = if single {
        display("view.tools.screenshot_print.dialog_title")
    } else {
        display_with(
            "view.tools.screenshot_print.dialog_title_many",
            &[("count", &open.paths.len().to_string())],
        )
    };
    let dialog = Dialog::new("media-print", title)
        .open(true)
        .fit()
        .width(560.0)
        .child(
            col()
                .key("dialog-body")
                .px(16.0)
                .pt(2.0)
                .pb(20.0)
                .w_full()
                .gap(8.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .children(body),
        )
        .on_close(|s: &mut State| s.features.media.print.open = None);
    dialog.build(k, layer);
}
