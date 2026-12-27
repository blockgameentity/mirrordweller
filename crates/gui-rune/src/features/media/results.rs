//! What a search found: the same grid, or a sortable table.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::model::{self, SortKey};
use super::state::Shot;
use super::{browse, grid, load, viewer};
use crate::i18n::display;
use crate::state::State;
use crate::ui::{self, icons};

const ROW: f32 = 52.0;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let media = &s.features.media;
    let search = &media.search;
    let content = if search.loading && search.found.is_empty() {
        el().key("results-loading").w_full().h_full().center().child(
            col()
                .items_center()
                .gap(8.0)
                .child(Spinner::new().build(k))
                .child(
                    text(display("view.tools.loading.searching_screenshots"))
                        .font(k.ty.ui)
                        .color(k.c.text_base),
                )
                .child(
                    text(display(
                        "view.tools.loading.resolving_file_list_and_metadata_summaries",
                    ))
                    .font(crate::ui::small_print(k))
                    .color(k.c.text_muted)
                    .wrap(),
                ),
        )
    } else if let Some(error) = &search.error {
        ui::empty(
            k,
            &icons::CIRCLE_ALERT,
            &crate::i18n::display("dialog.user.empty.no_results"),
            error,
            Some(
                Button::new(display("common.actions.refresh"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(load::search)
                    .build(k),
            ),
        )
    } else if search.found.is_empty() {
        ui::empty(
            k,
            &icons::SEARCH,
            &crate::i18n::display("dialog.user.empty.no_results"),
            &crate::i18n::t("ui.media.no_results_hint", "Try other words, people or dates."),
            None,
        )
    } else if search.list {
        table(s, k)
    } else {
        browse::pictures(s, k, false)
    };
    col()
        .key("media-results")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(content.w_full().grow(1.0).min_h(0.0))
        .children(super::bars::progress(s, k))
        .children(super::bars::selection_bar(s, k, layer))
}

/// Which columns there is room for, and how wide.
fn columns(s: &State) -> Vec<(SortKey, &'static str, f32)> {
    let media = &s.features.media;
    let room = if media.width > 0.0 { media.width } else { 720.0 };
    let matching = !media.search.scope.people.is_empty() || !media.search.scope.text.is_empty();
    let mut out = vec![(SortKey::Date, "dialog.screenshot_metadata.col_date", 140.0)];
    out.push((SortKey::World, "dialog.screenshot_metadata.col_world", 0.0));
    if matching {
        out.push((SortKey::Match, "dialog.screenshot_metadata.col_match", 0.0));
    }
    if room > 640.0 {
        out.push((SortKey::Author, "dialog.screenshot_metadata.col_author", 130.0));
    }
    if room > 520.0 {
        out.push((SortKey::Players, "dialog.screenshot_metadata.col_players", 72.0));
    }
    out
}

/// The last column, which does not sort; only a wide page has room for it.
fn shows_resolution(s: &State) -> bool {
    s.features.media.width > 760.0
}

const RESOLUTION: f32 = 96.0;

fn sized(cell: El, width: f32) -> El {
    if width > 0.0 {
        cell.w(width)
    } else {
        cell.grow(1.0).min_w(0.0)
    }
}

fn sort_by(s: &mut State, key: SortKey) {
    let search = &mut s.features.media.search;
    if search.sort == key {
        search.ascending = !search.ascending;
    } else {
        search.sort = key;
        search.ascending = key != SortKey::Date;
    }
    super::refresh(s);
}

fn table(s: &State, k: &Kit) -> El {
    let search = &s.features.media.search;
    let mut head = row().w_full().px(16.0).gap(8.0).items_center().child(el().w(64.0));
    for (key, label, width) in columns(s) {
        let mut button = Button::new(display(label))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| sort_by(s, key));
        if search.sort == key {
            button = button.icon(if search.ascending {
                &icons::CHEVRON_UP
            } else {
                &icons::CHEVRON_DOWN
            });
        }
        head = head.child(sized(el().child(button.build(k).key(label.to_owned())), width));
    }
    if shows_resolution(s) {
        let title = text(display("dialog.screenshot_metadata.col_resolution"))
            .font(k.ty.small_medium)
            .color(k.c.text_muted)
            .truncate();
        head = head.child(el().w(RESOLUTION).child(title));
    }
    let count = s.features.media.grid.shown.len();
    let list = ui::rows(
        "media-table",
        count,
        ROW,
        |s: &State, at| {
            std::borrow::Cow::Borrowed(
                s.features.media.grid.shown.get(at).map_or("", |shot| shot.path.as_str()),
            )
        },
        |s: &State, at| match s.features.media.grid.shown.get(at) {
            Some(shot) => line(s, &crate::ui::kit(s), shot),
            None => el().h(ROW),
        },
    );
    col()
        .key("media-results-table")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(head)
        .child(list.grow(1.0).min_h(0.0))
}

fn line(s: &State, k: &Kit, shot: &Shot) -> El {
    let media = &s.features.media;
    let meta = shot.metadata.as_ref();
    let selected = media.library.selected.contains(&shot.path);
    let look = media.pictures.thumb(&s.backend, &shot.path, shot.modified_at);
    let picture = grid::picture(k, look, 64.0, 36.0, SurfaceFit::Fill);
    let path = shot.path.clone();
    let mut out = row()
        .key(shot.path.clone())
        .role("button")
        .label(shot.file_name.clone())
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.surface_raised)
        .focusable(true)
        .on_press_tx(move |s: &mut State, tx| grid::press(s, &path, tx))
        .child(picture);
    if selected {
        out = out.fill(k.c.surface_raised);
    }
    let value = |key: SortKey| match key {
        SortKey::Date => model::date_time(model::captured_ms(shot)),
        SortKey::World => model::world_title(shot).unwrap_or("\u{2014}").to_owned(),
        SortKey::Match => model::matched(shot, &media.search.scope),
        SortKey::Author => {
            meta.and_then(|meta| meta.author.display_name.clone()).unwrap_or_default()
        }
        SortKey::Players => meta.map_or(0, |meta| meta.players.len()).to_string(),
    };
    for (key, _, width) in columns(s) {
        let color = if key == SortKey::World { k.c.text_base } else { k.c.text_muted };
        out = out.child(sized(
            el().child(text(value(key)).font(k.ty.ui).color(color).truncate()),
            width,
        ));
    }
    if shows_resolution(s) {
        let size = match (shot.width, shot.height) {
            (Some(width), Some(height)) if width > 0 && height > 0 => format!("{width}x{height}"),
            _ => "\u{2014}".to_owned(),
        };
        out = out.child(el().w(RESOLUTION).child(text(size).font(k.ty.ui).color(k.c.text_muted).truncate()));
    }
    let open = shot.path.clone();
    out.child(
        rune_kit::IconButton::new(&icons::EYE)
            .label(display("common.actions.open"))
            .help(display("common.actions.open"))
            .variant(rune_kit::IconButtonVariant::Ghost)
            .on_press_tx(move |s: &mut State, tx| viewer::open(s, &open, tx))
            .build(k)
            .key("open"),
    )
}
