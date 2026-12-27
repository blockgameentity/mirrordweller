//! The two pages: tabs, toolbar, the grid and what stands in for it.

use rune::{Cursor, El, Key, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit, SegmentedControl};

use super::state::{Place, PrintFilter};
use super::{actions, intake, load, tiles};
use crate::gallery::{FILE_TABS, Tab, UploadTarget};
use crate::i18n::{self, display};
use crate::inventory::CATEGORIES;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

fn tab_name(tab: Tab) -> String {
    match tab {
        Tab::Gallery => display("dialog.gallery_icons.gallery"),
        Tab::Icons => display("dialog.gallery_icons.icons"),
        Tab::Prints => i18n::display("dialog.gallery_icons.prints"),
    }
}

fn gallery_tabs(s: &State, k: &Kit) -> El {
    let labels: Vec<String> = Tab::ORDER
        .iter()
        .map(|&tab| {
            let shelf = s.features.gallery.shelf(Place::Files(tab));
            let ready = shelf.filter(|shelf| shelf.load == Load::Ready);
            let max = FILE_TABS.iter().find(|file| file.tab == tab).map_or(64, |file| file.max);
            match ready {
                Some(shelf) => format!("{} {}/{max}", tab_name(tab), shelf.items.len()),
                None => tab_name(tab),
            }
        })
        .collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let chosen = Tab::ORDER.iter().position(|tab| *tab == s.features.gallery.tab);
    SegmentedControl::new(&labels, chosen)
        .label(i18n::t("ui.gallery.kind", "Kind of picture"))
        .fit()
        .on_pick(|s: &mut State, at, _tx| {
            let Some(&tab) = Tab::ORDER.get(at) else { return };
            s.features.gallery.tab = tab;
            s.features.gallery.clear_selection();
            load::ensure(s, Place::Files(tab));
        })
        .build(k)
}

fn stock_tabs(s: &State, k: &Kit, place: Place) -> Vec<El> {
    let names: Vec<String> = CATEGORIES.iter().map(|c| display(c.label_key)).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let categories = SegmentedControl::new(&names, Some(s.features.gallery.category))
        .label(i18n::display("dialog.new_instance.category"))
        .fit()
        .on_pick(|s: &mut State, at, _tx| {
            s.features.gallery.category = at;
            if let Some(place) = super::state::place(s, Route::Inventory) {
                load::list(s, place);
            }
        })
        .build(k);
    let mut out = vec![categories, el().w(8.0)];
    let Place::Stock(category, current) = place else { return out };
    for tab in CATEGORIES.iter().filter(|c| c.key == category).flat_map(|c| c.tabs) {
        out.push(ui::chip(k, &format!("stock-{}", tab.key), &display(tab.label_key), tab.key == current, move |s, _| {
            s.features.gallery.sub_tabs.insert(category, tab.key);
            load::list(s, Place::Stock(category, tab.key));
        }));
    }
    out
}

/// The width the inventory's tabs and chips need by themselves.
const STOCK_LINE: f32 = 660.0;

/// The width from which the tabs and the buttons share a line: the gallery has more of both.
fn one_line(place: Place) -> f32 {
    if matches!(place, Place::Files(_)) { 1080.0 } else { 860.0 }
}

fn upload_buttons(s: &State, k: &Kit, target: UploadTarget) -> Vec<El> {
    let blocked = !crate::gallery::can_upload_target(target, super::state::is_vrc_plus(s))
        || s.features.gallery.uploading.is_some();
    let label = display("dialog.gallery_icons.paste_upload");
    let press = move |s: &mut State| intake::paste(s, target);
    // Named only where there is room for the name.
    let paste = if ui::phone() {
        rune_kit::IconButton::new(&icons::CLIPBOARD_PASTE)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .disabled(blocked)
            .on_press(press)
            .build(k)
    } else {
        Button::new(label).variant(ButtonVariant::Neutral).disabled(blocked).on_press(press).build(k)
    };
    let paste = paste.key("gallery-paste");
    vec![
        Button::new(display("dialog.gallery_icons.upload"))
            .variant(ButtonVariant::Contrast)
            .icon(&icons::UPLOAD)
            .disabled(blocked)
            .on_press_tx(move |s: &mut State, tx| intake::choose(s, target, tx))
            .build(k)
            .key("gallery-upload"),
        paste,
    ]
}

fn toolbar(s: &State, k: &Kit, place: Place) -> Vec<El> {
    let mut children = Vec::new();
    if let Place::Files(Tab::Prints) = place {
        let choices = [
            (PrintFilter::All, "view.tools.prints_filter.all"),
            (PrintFilter::Favorites, "view.tools.prints_filter.favorites"),
            (PrintFilter::Others, "view.tools.prints_filter.others"),
        ];
        for (filter, key) in choices {
            let on = s.features.gallery.print_filter == filter;
            children.push(ui::chip(k, key, &display(key), on, move |s, _| {
                s.features.gallery.print_filter = filter;
                s.features.gallery.clear_selection();
                s.features.gallery.touch(Tab::Prints.key());
            }));
        }
    }
    children.push(el().grow(1.0));
    if let Place::Files(tab @ (Tab::Gallery | Tab::Icons)) = place {
        let none = actions::current_id(s, tab).is_empty() || s.features.gallery.busy;
        let label = display(if tab == Tab::Gallery {
            "dialog.gallery_icons.clear_banner"
        } else {
            "dialog.gallery_icons.clear_profile_icon"
        });
        children.push(
            Button::new(label)
                .variant(ButtonVariant::Neutral)
                .disabled(none)
                .on_press(move |s: &mut State| actions::use_picture(s, tab, ""))
                .build(k)
                .key("gallery-clear"),
        );
    }
    if let Some(target) = intake::target(place) {
        // Together, so that neither goes to a line of its own.
        let uploads = upload_buttons(s, k, target);
        children.push(row().gap(6.0).items_center().children(uploads).key("gallery-uploads"));
    }
    children
}

fn notice(s: &State, k: &Kit, place: Place) -> Option<El> {
    let words = match place {
        Place::Files(Tab::Prints) => s.features.gallery.favorites.notice.clone(),
        _ => String::new(),
    };
    let locked = !super::state::is_vrc_plus(s)
        && matches!(place, Place::Files(_))
        && s.store.session.is_some();
    let words = if words.is_empty() && locked {
        display("dialog.inventory.requires_vrc_plus")
    } else {
        words
    };
    (!words.is_empty()).then(|| {
        row().w_full().px(crate::ui::edge()).pb(8.0).child(text(words).font(k.ty.ui).color(k.c.text_muted).wrap())
    })
}

fn body(s: &State, k: &Kit, place: Place) -> El {
    let Some(shelf) = s.features.gallery.shelf(place) else {
        return ui::loading(k, &Load::Loading, |_, _| {}).unwrap_or_else(el);
    };
    let retry = move |s: &mut State, _: &mut Tx| load::list(s, place);
    if shelf.items.is_empty() {
        if let Some(waiting) = ui::loading(k, &shelf.load, retry) {
            return waiting;
        }
    }
    if !tiles::visible(s, place).is_empty() {
        return tiles::view(s, place);
    }
    let again = || {
        Some(
            Button::new(display("dialog.gallery_icons.refresh"))
                .on_press(move |s: &mut State| load::list(s, place))
                .build(k),
        )
    };
    let (title, detail) = match place {
        Place::Files(Tab::Prints) => (
            display("empty_state.prints_title"),
            display("empty_state.prints_description"),
        ),
        Place::Files(_) => (
            display("empty_state.gallery_images_title"),
            display("empty_state.gallery_images_description"),
        ),
        Place::Stock(..) => (
            display("dialog.inventory.empty_title"),
            display("dialog.inventory.empty_description"),
        ),
    };
    ui::empty(k, &icons::IMAGE, &title, &detail, again())
}

pub fn page(s: &State, k: &Kit, place: Place) -> El {
    let mut top = match place {
        // Wider than a phone, where it slides sideways.
        Place::Files(_) if ui::phone() => {
            vec![ui::sliding(gallery_tabs(s, k)).w_full()]
        }
        Place::Files(_) => vec![gallery_tabs(s, k)],
        Place::Stock(..) => stock_tabs(s, k, place),
    };
    let mut tools = toolbar(s, k, place);
    let wide = crate::shell::page_width(s) >= if tools.len() > 1 { one_line(place) } else { STOCK_LINE };
    // The chips go down to the buttons together rather than one of them alone.
    if !wide && matches!(place, Place::Stock(..)) {
        tools.splice(0..0, top.drain(1..).skip(1));
    }
    let tabs = if tools.len() > 1 {
        ui::filter_bars(wide, top, tools)
    } else {
        ui::filter_bar(top).flex_wrap()
    };
    let mut head = col().w_full().child(tabs);
    head = head.children(super::selection::bar(s, k, place));
    head = head.children(notice(s, k, place));
    let mut content = el()
        .w_full()
        .child(body(s, k, place));
    if s.features.gallery.dropping && intake::target(place).is_some() {
        let name = match place {
            Place::Files(tab) => tab_name(tab),
            Place::Stock(category, _) => CATEGORIES
                .iter()
                .find(|c| c.key == category)
                .map_or_else(String::new, |c| display(c.label_key)),
        };
        content = content.child(
            el()
                .pin(Some(8.0), Some(8.0), Some(8.0), Some(8.0))
                .radius(12.0)
                .fill(k.c.page)
                .border(2.0, k.c.border_strong)
                .center()
                .child(
                    text(i18n::display_with("view.tools.file_drop.upload_to", &[("target", &name)]))
                        .font(k.ty.body_medium)
                        .color(k.c.text_base),
                ),
        );
    }
    ui::page("gallery-page", Some(head), content)
        .focusable(true)
        .cursor(Cursor::Default)
        .on_layout(|s: &mut State, rect: [f32; 4]| {
            if (s.features.gallery.width - rect[2]).abs() > 0.5 {
                s.features.gallery.width = rect[2];
            }
        })
        .on_pointer_move(|s: &mut State, at| s.features.gallery.pointer = [at.x, at.y])
        .on_drop_files(move |s: &mut State, files, _tx| {
            s.features.gallery.dropping = false;
            intake::dropped(s, place, files);
        })
        .on_drop_hover(|s: &mut State, over, _tx| s.features.gallery.dropping = over)
        .on_key(move |s: &mut State, event, _tx| {
            if event.key == Key::Escape && !s.features.gallery.selected.is_empty() {
                s.features.gallery.clear_selection();
                return true;
            }
            let paste = event.is_command('v');
            match intake::target(place) {
                Some(target) if paste => {
                    intake::paste(s, target);
                    true
                }
                _ => false,
            }
        })
}

