//! The "Mine" tab: the bar over the list, and the list or why there is none.

use rune::{El, TextEdit, Tx, col, row, spacer};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, SegmentedControl,
    TextInput,
};

use super::layout::{self, View};
use super::model::Filters;
use super::{Source, filters, grid, load, localtest, menu, phone, table};
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

/// Under this width the bar's less used controls move to a second line.
pub const NARROW: f32 = 760.0;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::MyAvatars {
        return None;
    }
    let slice = &s.features.avatars;
    let body = body(s, k, layer);
    let mut content = col()
        .key("my-avatars-content")
        .w_full()
        .h_full()
        .min_h(0.0)
        .on_layout(|s: &mut State, rect: [f32; 4]| {
            if (s.features.avatars.width - rect[2]).abs() > 0.5 {
                s.features.avatars.width = rect[2];
            }
        })
        .child(body.w_full().grow(1.0).min_h(0.0));
    if let Some(menu) = menu::context(s, k, layer) {
        content = content.child(menu);
    }
    content = content.child(table::column_menu(s, k, layer));
    let bar = bar(s, k, layer, slice.width);
    Some(ui::page("my-avatars", Some(bar), content))
}

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::MyAvatars {
        return Vec::new();
    }
    let mut named = Vec::new();
    if localtest::available() {
        let label = i18n::display("view.my_avatars.action.open_local_test_avatars");
        named.push(ui::HeadAction::new("my-avatars-local-test", label, |s, _| localtest::open(s)));
    }
    let loading = s.features.avatars.load == Load::Loading;
    let label = i18n::display("view.my_avatars.action.refresh_avatar_inventory");
    let refresh = IconButton::new(&icons::REFRESH_CW)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .disabled(loading || s.store.me().is_empty())
        .on_press(load::load)
        .build(k)
        .key("my-avatars-refresh");
    let mut out = ui::head_actions(s, k, layer, "my-avatars-more", named);
    // The menu is last, as everywhere.
    out.insert(if ui::phone() { 0 } else { out.len() }, refresh);
    out
}

fn pick_source(s: &mut State, source: Source) {
    let slice = &mut s.features.avatars;
    if slice.source == source {
        return;
    }
    slice.source = source;
    slice.rows.clear();
    slice.shown.clear();
    slice.menu = None;
    load::load(s);
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>, width: f32) -> El {
    let slice = &s.features.avatars;
    let narrow = width > 0.0 && width < NARROW;
    let placeholder = i18n::display("common.actions.search");
    let mut search = TextInput::new(&slice.search)
        .label(placeholder.clone())
        .placeholder(placeholder)
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.avatars.search })
        .on_change(|s: &mut State, _: &mut Tx| super::refilter(s));
    if !slice.search.text.is_empty() {
        search = search.clear_button();
    }
    let search = search.build(k).key("my-avatars-search");

    let mut first = row().w_full().gap(6.0).items_center();
    if slice.has_licensed || slice.source == Source::Licensed {
        let labels = [
            i18n::display("view.my_avatars.source.own"),
            i18n::display("view.my_avatars.source.licensed"),
        ];
        first = first.child(
            SegmentedControl::new(&labels, Some(usize::from(slice.source == Source::Licensed)))
                .fit()
                .label(i18n::t("ui.avatars.source", "Which avatars"))
                .on_pick(|s: &mut State, index, _| {
                    pick_source(s, if index == 0 { Source::Own } else { Source::Licensed });
                })
                .build(k)
                .key("my-avatars-source")
                .shrink(),
        );
    }
    first = first.child(if narrow { search.grow(1.0).w(0.0).min_w(120.0) } else { search.w(300.0).shrink() });

    let mut tools: Vec<El> = vec![filters::button(s, k, layer)];
    if slice.view == View::Grid {
        tools.push(filters::sort(s, k, layer));
        tools.push(filters::density(s, k, layer));
    } else if ui::phone() {
        tools.push(crate::features::people::grid_menu::sorting(layout::Columns, s, k, layer));
    } else {
        tools.push(table::columns_button(s, k, layer));
    }
    let labels = [
        i18n::display("view.my_avatars.action.show_avatar_grid"),
        i18n::display("view.my_avatars.action.show_avatar_table"),
    ];
    tools.push(
        SegmentedControl::new(&["", ""], Some(usize::from(slice.view == View::Table)))
            .icon(0, &icons::LAYOUT_GRID)
            .icon(1, &icons::LIST)
            .help(0, labels[0].clone())
            .help(1, labels[1].clone())
            .fit()
            .label(i18n::display("view.feed.toolbar.view_label"))
            .on_pick(|s: &mut State, index, _| {
                layout::set_view(s, if index == 0 { View::Grid } else { View::Table });
            })
            .build(k)
            .key("my-avatars-view")
            .shrink(),
    );

    let bar = col().key("filter-bar").w_full().px(crate::ui::edge()).pb(12.0).gap(6.0);
    if narrow {
        bar.child(first).child(
            row().w_full().gap(6.0).items_center().children((!ui::phone()).then(spacer)).children(tools),
        )
    } else {
        bar.child(first.child(spacer()).children(tools))
    }
}

fn body(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.avatars;
    if slice.rows.is_empty() {
        if let Load::Failed(error) = &slice.load {
            return ui::empty(
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.my_avatars.error.avatar_inventory_failed_to_load"),
                error,
                Some(refresh_button(k, "common.actions.refresh")),
            );
        }
        if let Some(loading) = ui::loading(k, &slice.load, |s, _| load::load(s)) {
            return loading;
        }
        return ui::empty(
            k,
            &icons::PERSON_STANDING,
            &i18n::display("empty_state.my_avatars_title"),
            &i18n::display("empty_state.my_avatars_description"),
            Some(refresh_button(k, "common.actions.refresh")),
        );
    }
    if slice.shown.is_empty() {
        let clear = Button::new(i18n::display("view.my_avatars.action.clear_filters"))
            .variant(ButtonVariant::Neutral)
            .on_press(|s: &mut State| {
                s.features.avatars.filters = Filters::default();
                s.features.avatars.search = TextEdit::default();
                super::refilter(s);
            })
            .build(k)
            .key("my-avatars-clear");
        return ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("view.my_avatars.empty.no_avatars_match_the_current_filters"),
            &i18n::display(
                "view.my_avatars.label.broaden_the_filters_or_search_query_to_see_more_avatars",
            ),
            Some(clear),
        );
    }
    match slice.view {
        View::Grid => grid::view(s, k),
        View::Table if ui::phone() => phone::list(s, k),
        View::Table => table::view(s, k, layer),
    }
}

fn refresh_button(k: &Kit, label: &str) -> El {
    Button::new(i18n::display(label))
        .variant(ButtonVariant::Neutral)
        .on_press(load::load)
        .build(k)
        .key("my-avatars-empty-refresh")
}
