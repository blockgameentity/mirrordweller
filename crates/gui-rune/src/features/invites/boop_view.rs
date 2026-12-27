//! The emoji picker.

use rune::{col, el, row, spacer, text, El, ScrollSpec, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, Kit, SegmentedControl, Spinner};

use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::icons;

use super::boop::{self, Boop, Choice, Source};

type Reload = fn(&mut State);

/// How many emojis stand in a line, and how tall one is. They share the width.
fn tiles_across() -> (usize, f32) {
    if crate::ui::phone() { (4, 76.0) } else { (6, 88.0) }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(state) = &s.features.invites.boop else { return };
    let mut sources = Vec::new();
    if !state.recent.is_empty() {
        sources.push((Source::Recent, i18n::display("dialog.boop_dialog.recent")));
    }
    sources.push((Source::Default, i18n::display("dialog.boop_dialog.default_emojis")));
    if boop::supporter(s) {
        sources.push((Source::Custom, i18n::display("dialog.inventory.custom")));
    }
    sources.push((Source::Inventory, i18n::display("dialog.boop_dialog.inventory_emojis")));

    let labels: Vec<String> = sources.iter().map(|(_, label)| label.clone()).collect();
    let at = sources.iter().position(|(source, _)| *source == state.source);
    let values: Vec<Source> = sources.iter().map(|(source, _)| *source).collect();
    let tabs = SegmentedControl::new(&labels, at)
        .fit()
        .label(i18n::display("dialog.boop_dialog.header"))
        .on_pick(move |s: &mut State, i, _tx: &mut Tx| {
            if let (Some(boop), Some(source)) = (s.features.invites.boop.as_mut(), values.get(i)) {
                boop.source = *source;
            }
        })
        .build(k);
    let mut head = row().w_full().gap(8.0).items_center();
    head = if crate::ui::phone() {
        // Wider than a phone in a long language, where they slide sideways.
        head.child(crate::ui::sliding(tabs).grow(1.0).w(0.0))
    } else {
        head.child(tabs).child(spacer())
    };
    let refresh: Option<(Reload, &Load)> = match state.source {
        Source::Custom => Some((boop::load_custom, &state.custom.load)),
        Source::Inventory => Some((boop::load_inventory, &state.inventory.load)),
        _ => None,
    };
    if let Some((reload, load)) = refresh {
        head = head.child(
            IconButton::new(&icons::REFRESH_CW)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(i18n::display("common.actions.refresh"))
                .help(i18n::display("common.actions.refresh"))
                .disabled(*load == Load::Loading || state.sending)
                .on_press(reload)
                .build(k)
                .key("boop-refresh"),
        );
    }

    let mut content = col().w_full().gap(8.0).child(head).child(grid(s, k, state));
    if !state.error.is_empty() {
        content = content.child(text(state.error.clone()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap());
    }
    let mut footer = row().w_full().gap(8.0).items_center().child(
        Button::new(i18n::display("dialog.boop_dialog.emoji_manager"))
            .variant(ButtonVariant::Neutral)
            .disabled(state.sending)
            .on_press_tx(|s: &mut State, tx| {
                s.features.invites.boop = None;
                crate::shell::go(s, Route::Inventory, tx);
            })
            .build(k)
            .key("boop-manager"),
    );
    footer = footer.child(spacer());
    if state.sending {
        footer = footer.child(Spinner::new().build(k));
    }
    content = content.child(
        footer
            .child(
                Button::new(i18n::display("common.actions.cancel"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut State| s.features.invites.boop = None)
                    .build(k)
                    .key("boop-cancel"),
            )
            .child(
                Button::new(i18n::display("dialog.boop_dialog.send"))
                    .variant(ButtonVariant::Contrast)
                    .disabled(state.sending)
                    .on_press(boop::send)
                    .build(k)
                    .key("boop-send"),
            ),
    );
    let target = if state.name.is_empty() {
        i18n::display("view.notification.action.send_boop")
    } else {
        state.name.clone()
    };
    Dialog::new("boop", i18n::display("dialog.boop_dialog.header"))
        .open(true)
        .fit()
        .width(620.0)
        .description(target)
        .child(super::dialog_body(content))
        .on_close(|s: &mut State| s.features.invites.boop = None)
        .build(k, layer);
}

fn grid(s: &State, k: &Kit, state: &Boop) -> El {
    let defaults;
    // `None` first: a boop may carry no emoji.
    let mut tiles: Vec<Option<&Choice>> = Vec::new();
    let (items, load, empty): (&[Choice], &Load, String) = match state.source {
        Source::Recent => (&state.recent, &Load::Ready, "empty_state.search_no_results".into()),
        Source::Default => {
            defaults = boop::defaults();
            (&defaults, &Load::Ready, "empty_state.search_no_results".into())
        }
        Source::Custom => {
            (&state.custom.items, &state.custom.load, "empty_state.search_no_results".into())
        }
        Source::Inventory => (
            &state.inventory.items,
            &state.inventory.load,
            "dialog.boop_dialog.no_inventory_emojis".into(),
        ),
    };
    let note = |child: El| col().w_full().h(300.0).center().child(child);
    match load {
        Load::Loading => return note(Spinner::new().build(k)),
        Load::Failed(error) => {
            return note(text(error.clone()).font(k.ty.ui).color(k.c.danger.fg).wrap())
        }
        _ => {}
    }
    if items.is_empty() {
        return note(text(i18n::display(&empty)).font(k.ty.ui).color(k.c.text_muted));
    }
    if matches!(state.source, Source::Recent | Source::Default) {
        tiles.push(None);
    }
    tiles.extend(items.iter().map(Some));
    let mut body = col().w_full().gap(6.0);
    let (across, tall) = tiles_across();
    for line in tiles.chunks(across) {
        let mut row_el = row().w_full().gap(6.0);
        for choice in line {
            row_el = row_el.child(tile(s, k, state, *choice).grow(1.0).w(0.0).h(tall));
        }
        // The last line keeps to the columns.
        for _ in line.len()..across {
            row_el = row_el.child(el().grow(1.0).w(0.0));
        }
        body = body.child(row_el);
    }
    col().key("boop-grid").w_full().h(300.0).scroll(ScrollSpec::default()).child(body)
}

fn tile(s: &State, k: &Kit, state: &Boop, choice: Option<&Choice>) -> El {
    let selected = match (&state.choice, choice) {
        (None, None) => true,
        (Some(chosen), Some(choice)) => chosen.same(choice),
        _ => false,
    };
    let name = match choice {
        None => i18n::display("dialog.gallery_select.none"),
        Some(choice) if choice.name.is_empty() => i18n::display("dialog.gallery_icons.emoji"),
        Some(choice) => choice.name.clone(),
    };
    let picture = match choice {
        None => rune::icon(&icons::BAN, 28.0).color(k.c.icon_faint),
        Some(choice) => match s.ui.images.get(&s.backend, &choice.image_url, if choice.sheet.is_some() { 512.0 } else { 64.0 }) {
            Some(pixels) if choice.sheet.is_some() => {
                el().children(choice.sheet.map(|sheet| crate::features::gallery::sprite::view(&pixels, sheet, 56.0)))
            }
            Some(pixels) => el().size(56.0, 56.0).pixels_fit(&pixels, SurfaceFit::Fit),
            None => rune::icon(&icons::IMAGE, 28.0).color(k.c.icon_faint),
        },
    };
    let value = choice.cloned();
    let key = value.as_ref().map_or_else(|| "none".to_owned(), |choice| choice.id.clone());
    let mut tile = col()
        .key(format!("emoji-{key}"))
        .role("button")
        .label(name.clone())
        .help(name)
        .checked(selected)
        .center()
        .radius(8.0)
        .border(1.0, if selected { k.c.border_focus } else { k.c.border_muted })
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            if let Some(boop) = s.features.invites.boop.as_mut() {
                if boop.sending {
                    return;
                }
                // A second press takes the emoji off again.
                boop.choice = match (&boop.choice, &value) {
                    (Some(chosen), Some(value)) if chosen.same(value) => None,
                    _ => value.clone(),
                };
            }
        })
        .child(picture);
    if selected {
        tile = tile.fill(k.c.hover);
    }
    tile
}
