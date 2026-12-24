//! The pages shown in turn, and the lines of each.

use rune::{El, Icon, TextEdit, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem,
    TextArea, TextInput,
};
use vrcx_0_application_game::chatbox::{ChatboxPage, ChatboxPageLine, CHATBOX_LIMITS};

use super::model::{Preset, PRESETS, SYMBOLS};
use super::view_cards::{counter, fold, note, say};
use super::view_formats::{self, At};
use super::view_order;
use super::{edit, Chatbox};
use crate::features::tools::common;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

fn word(key: &str) -> String {
    say(&format!("pages.{key}"))
}

fn close(s: &mut State) {
    s.ui.open = None;
}

fn menu(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    id: String,
    label: String,
    picture: &'static Icon,
    fill: impl FnOnce(Menu) -> Menu,
) -> El {
    let open = s.ui.is_open(&id);
    let toggled = id.clone();
    let trigger = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(picture)
        .on_press(move |s: &mut State| s.ui.toggle(&toggled))
        .build(k)
        .key(id.clone());
    let mut menu = Menu::new(format!("{id}-menu")).trigger(trigger).open(open).on_close(close);
    if open {
        menu = fill(menu);
    }
    menu.build(k, layer)
}

/// The presets by group, each written the way it would read in game.
fn preset_items(
    mut menu: Menu,
    samples: &[String],
    pick: impl Fn(&mut State, &'static Preset) + Clone + 'static,
) -> Menu {
    let mut group = "";
    for (index, preset) in PRESETS.iter().enumerate() {
        if preset.group != group {
            group = preset.group;
            menu = menu.group_label(say(&format!("preset_groups.{group}")));
        }
        let sample = samples.get(index).filter(|sample| !sample.is_empty()).cloned();
        let shown = sample.unwrap_or_else(|| preset.template()).replace('\n', "  ⏎  ");
        let pick = pick.clone();
        menu = menu.item(MenuItem::new(shown).key(preset.id).on_select_tx(move |s: &mut State, _tx| {
            s.ui.open = None;
            pick(s, preset);
        }));
    }
    menu
}

fn small_icon(
    k: &Kit,
    key: &str,
    label: String,
    picture: &'static Icon,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .disabled(!enabled)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

struct Place<'a> {
    page: &'a str,
    index: usize,
    count: usize,
}

fn line_tools(
    s: &State,
    chatbox: &Chatbox,
    k: &Kit,
    layer: &mut Vec<El>,
    place: Place,
    line: &ChatboxPageLine,
) -> El {
    let ids = || (place.page.to_owned(), line.id.clone());
    let id = |name: &str| format!("chatbox-{name}-{}-{}", place.page, line.id);
    let (page, at) = ids();
    let values = menu(s, k, layer, id("values"), say("editor.insert_variable"), &icons::PLUS, |mut menu| {
        for variable in crate::chatbox::VARIABLES {
            let (page, at) = (page.clone(), at.clone());
            menu = menu.item(
                MenuItem::new(say(&format!("variables.{variable}")))
                    .key(*variable)
                    .shortcut(format!("{{{variable}}}"))
                    .on_select_tx(move |s: &mut State, tx| {
                        s.ui.open = None;
                        edit::insert(s, &page, &at, &format!("{{{variable}}}"), tx);
                    }),
            );
        }
        menu
    });
    let (page, at) = ids();
    let symbols = menu(s, k, layer, id("symbols"), say("editor.insert_symbol"), &icons::SMILE, |mut menu| {
        for symbol in SYMBOLS {
            let (page, at) = (page.clone(), at.clone());
            menu = menu.item(MenuItem::new(symbol).key(symbol).on_select_tx(move |s: &mut State, tx| {
                s.ui.open = None;
                edit::insert(s, &page, &at, symbol, tx);
            }));
        }
        menu
    });
    let (page, at) = ids();
    let presets = menu(s, k, layer, id("presets"), say("editor.presets"), &icons::SPARKLES, |menu| {
        preset_items(menu, &chatbox.samples, move |s, preset| {
            edit::apply_preset(s, &page, &at, preset);
        })
    });
    let shift = |name: &str, label: String, picture, enabled, by: isize| {
        let (page, at) = ids();
        small_icon(k, name, label, picture, enabled, move |s, _tx| {
            edit::move_line(s, &page, &at, by);
        })
    };
    let up = i18n::t("ui.tools.chatbox.line_up", "Move line up");
    let down = i18n::t("ui.tools.chatbox.line_down", "Move line down");
    let (page, at) = ids();
    row()
        .key("line-tools")
        .w_full()
        .gap(2.0)
        .items_center()
        .flex_wrap()
        .child(values)
        .child(symbols)
        .child(presets)
        .child(rune::spacer())
        .child(shift("line-up", up, &icons::ARROW_UP, place.index > 0, -1))
        .child(shift("line-down", down, &icons::ARROW_DOWN, place.index + 1 < place.count, 1))
        .child(small_icon(k, "line-remove", word("remove_line"), &icons::X, true, move |s, _tx| {
            edit::remove_line(s, &page, &at);
        }))
}

fn line_editor(
    s: &State,
    chatbox: &Chatbox,
    k: &Kit,
    layer: &mut Vec<El>,
    place: Place,
    line: &ChatboxPageLine,
) -> El {
    let page_id = place.page;
    let mut editor = col().key(format!("line-{}", line.id)).w_full().gap(3.0);
    let key = edit::line_key(page_id, &line.id);
    if let Some(draft) = chatbox.drafts.get(&key) {
        let (page, at) = (page_id.to_owned(), line.id.clone());
        let (changed_page, changed_line) = (page.clone(), at.clone());
        let edited = key.clone();
        let label = say("editor.template_placeholder");
        editor = editor.child(
            TextArea::new(draft)
                .label(label.clone())
                .placeholder(label)
                .width(None)
                .auto_grow(1, 6)
                .on_edit(move |s: &mut State| -> &mut TextEdit {
                    s.features.tools.chatbox.drafts.edit(&edited)
                })
                .on_change(move |s: &mut State, _tx| {
                    edit::cap_line(s, &changed_page, &changed_line);
                })
                .on_blur(move |s: &mut State, _| edit::commit_line(s, &page, &at))
                .build(k)
                .key(key)
                .w_full(),
        );
        let max = CHATBOX_LIMITS.max_template_chars as usize;
        let used = crate::chatbox::char_count(&draft.text);
        editor = editor.child(row().w_full().child(rune::spacer()).child(counter(k, used, max)));
    }
    let used = crate::chatbox::template_variables(&line.template);
    let at = At { page: page_id, line: &line.id };
    editor = editor.child(line_tools(s, chatbox, k, layer, place, line));
    editor.children(view_formats::controls(s, chatbox, k, layer, at, line.formats, &used))
}

fn seconds(chatbox: &Chatbox, k: &Kit, page: &ChatboxPage) -> Option<El> {
    let key = edit::seconds_key(&page.id);
    let draft = chatbox.drafts.get(&key)?;
    let (on_blur, on_submit, edited) = (page.id.clone(), page.id.clone(), key.clone());
    let input = TextInput::new(draft)
        .label(word("seconds"))
        .width(Some(60.0))
        .on_edit(move |s: &mut State| -> &mut TextEdit {
            s.features.tools.chatbox.drafts.edit(&edited)
        })
        .on_blur(move |s: &mut State, _| edit::commit_seconds(s, &on_blur))
        .on_submit(move |s: &mut State, _| edit::commit_seconds(s, &on_submit))
        .build(k)
        .key(key);
    Some(
        row()
            .key("seconds")
            .gap(5.0)
            .items_center()
            .child(input)
            .child(text(word("seconds")).font(k.ty.small).color(k.c.text_muted)),
    )
}

fn page_block(
    s: &State,
    chatbox: &Chatbox,
    k: &Kit,
    layer: &mut Vec<El>,
    page: &ChatboxPage,
    index: usize,
    count: usize,
) -> El {
    let active = chatbox
        .status
        .as_ref()
        .filter(|status| status.activity == "status")
        .is_some_and(|status| status.page_id.as_deref() == Some(page.id.as_str()));
    let on = page.enabled;
    let mut title = i18n::display_with("view.tools.chatbox.pages.page", &[("index", &(index + 1).to_string())]);
    if !on {
        title = format!("{title} · {}", word("page_off"));
    }
    let (toggled, up, down, removed) =
        (page.id.clone(), page.id.clone(), page.id.clone(), page.id.clone());
    let head = row()
        .key("page-head")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(common::switch(k, "page-on", &word("page_enabled"), on, move |s, _tx| {
            edit::set_page(s, &toggled, |page| page.enabled = !on);
        }))
        .child(
            text(title)
                .font(k.ty.ui)
                .color(if on { k.c.text_base } else { k.c.text_muted })
                .grow(1.0)
                .truncate(),
        )
        .children(seconds(chatbox, k, page))
        .child(small_icon(
            k,
            "page-up",
            i18n::t("ui.tools.chatbox.page_up", "Move page up"),
            &icons::ARROW_UP,
            index > 0,
            move |s, _tx| edit::move_page(s, &up, -1),
        ))
        .child(small_icon(
            k,
            "page-down",
            i18n::t("ui.tools.chatbox.page_down", "Move page down"),
            &icons::ARROW_DOWN,
            index + 1 < count,
            move |s, _tx| edit::move_page(s, &down, 1),
        ))
        .child(small_icon(k, "page-remove", word("remove_page"), &icons::TRASH2, true, move |s, _tx| {
            edit::remove_page(s, &removed);
        }));

    let mut block = col()
        .key(format!("chatbox-page-{}", page.id))
        .w_full()
        .padding(8.0)
        .gap(10.0)
        .radius(8.0)
        .border(1.0, if active { k.c.border_strong } else { k.c.border_muted })
        .child(head);
    let lines = page.lines.len();
    if lines == 0 {
        block = block.child(note(k, word("empty_page")));
    }
    for (at, line) in page.lines.iter().enumerate() {
        let place = Place { page: &page.id, index: at, count: lines };
        block = block.child(line_editor(s, chatbox, k, layer, place, line));
    }
    if lines < CHATBOX_LIMITS.max_lines_per_page as usize {
        let page_id = page.id.clone();
        let add = menu(
            s,
            k,
            layer,
            format!("chatbox-add-line-{}", page.id),
            word("add_line"),
            &icons::PLUS,
            |menu| {
                let blank = page_id.clone();
                let menu = menu
                    .item(MenuItem::new(word("blank_line")).key("blank").on_select_tx(
                        move |s: &mut State, _tx| {
                            s.ui.open = None;
                            edit::add_line(s, &blank, None);
                        },
                    ))
                    .separator();
                preset_items(menu, &chatbox.samples, move |s, preset| {
                    edit::add_line(s, &page_id, Some(preset));
                })
            },
        );
        block = block.child(row().key("add-line").child(add));
    }
    block
}

pub(super) fn card_view(s: &State, chatbox: &Chatbox, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(config) = &chatbox.config else { return col() };
    let on = config.status_enabled;
    let description = if on {
        i18n::display_with(
            "view.tools.chatbox.pages.summary",
            &[
                ("on", &config.pages.iter().filter(|page| page.enabled).count().to_string()),
                ("total", &config.pages.len().to_string()),
            ],
        )
    } else {
        say("module_off")
    };
    let action = common::switch(k, "chatbox-status-on", &word("enabled"), on, move |s, _tx| {
        edit::update(s, |config| config.status_enabled = !on);
    });
    fold(chatbox, k, "status", (word("title"), description), on, action, || {
        let count = config.pages.len();
        let arranging = chatbox.order.on;
        let mut body: Vec<El> = if arranging {
            view_order::lists(chatbox, k, &config.pages)
        } else {
            config
                .pages
                .iter()
                .enumerate()
                .map(|(index, page)| page_block(s, chatbox, k, layer, page, index, count))
                .collect()
        };
        let mut foot = row().key("add-page").w_full().gap(6.0).items_center();
        if !arranging && count < CHATBOX_LIMITS.max_pages as usize {
            foot = foot.child(
                Button::new(word("add_page"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::PLUS)
                    .on_press(edit::add_page)
                    .build(k)
                    .key("chatbox-add-page"),
            );
        }
        body.push(foot.child(rune::spacer()).child(view_order::toggle(k, arranging)));
        body.push(note(k, word("hint")));
        body
    })
}
