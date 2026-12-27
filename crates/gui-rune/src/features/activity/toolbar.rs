//! Mode, range, paging and density.

use rune::{col, row, El, Tx};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, SegmentedControl};

use super::model::{Density, Mode};
use super::{control, journey_load, load, range};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

fn icon_button(
    k: &Kit,
    key: &str,
    icon: &'static rune::Icon,
    label: String,
    enabled: bool,
    press: impl Fn(&mut State) + 'static,
) -> El {
    IconButton::new(icon)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .disabled(!enabled)
        .on_press(press)
        .build(k)
        .key(key.to_owned())
}

pub fn refresh(s: &State, k: &Kit) -> El {
    let slice = &s.features.activity;
    let journey = slice.prefs.mode == Mode::Journey;
    let busy = if journey { slice.journey.busy() } else { slice.loading };
    icon_button(
        k,
        "activity-refresh",
        &icons::REFRESH_CW,
        i18n::display("common.actions.refresh"),
        !busy,
        |s| {
            if s.features.activity.prefs.mode == Mode::Journey {
                journey_load::reload(s);
            } else {
                load::reload(s, true);
            }
        },
    )
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.activity;
    let mode = slice.prefs.mode;
    let labels = [
        i18n::display("view.activity.mode.overview"),
        i18n::display("view.activity.mode.journey"),
    ];
    let modes = SegmentedControl::new(&labels, Some(usize::from(mode == Mode::Journey)))
        .label(i18n::display("view.feed.toolbar.view_label"))
        .fit()
        .on_pick(|s: &mut State, i, _tx: &mut Tx| {
            control::set_mode(s, if i == 1 { Mode::Journey } else { Mode::Overview });
        })
        .build(k)
        .key("activity-mode");
    let mut bar = row()
        .key("activity-bar")
        .w_full()
        .px(crate::ui::edge())
        .pb(12.0)
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(modes);
    if mode == Mode::Overview {
        let mut ranges = Vec::new();
        for range in crate::activity::RANGES {
            let range: &'static str = range;
            let label = if range == "all" {
                i18n::display("view.activity.range.all")
            } else {
                i18n::display_with("view.activity.range.days", &[("days", range)])
            };
            let on = slice.window.is_none() && slice.prefs.range == range;
            ranges.push(crate::ui::chip(
                k,
                &format!("activity-range-{range}"),
                &label,
                on,
                move |s: &mut State, _tx| control::set_range(s, range),
            ));
        }
        let paging = slice.window.is_some() || slice.prefs.range != "all";
        let mut custom = row().gap(4.0).items_center();
        if paging {
            custom = custom.child(icon_button(
                k,
                "activity-previous",
                &icons::CHEVRON_LEFT,
                i18n::display("view.activity.range.previous"),
                control::can_go_back(s),
                |s| control::page_window(s, false),
            ));
        }
        custom = custom.child(range::button(
            s,
            k,
            layer,
            range::Target::Overview,
            control::window_dates(s),
            i18n::display("view.activity.range.custom"),
        ));
        if paging {
            custom = custom.child(icon_button(
                k,
                "activity-next",
                &icons::CHEVRON_RIGHT,
                i18n::display("view.activity.range.next"),
                control::can_go_forward(s),
                |s| control::page_window(s, true),
            ));
        }
        if crate::ui::phone() {
            let bar = bar.pb(8.0).child(rune::spacer()).child(custom);
            return col().w_full().child(bar).child(crate::ui::chip_bar("activity-ranges", ranges));
        }
        return bar.children(ranges).child(custom);
    }
    bar = bar.child(range::button(
        s,
        k,
        layer,
        range::Target::Journey,
        slice.journey.range,
        i18n::display("view.activity.journey.all_dates"),
    ));
    if slice.journey.range.is_some() {
        bar = bar.child(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| control::set_journey_range(s, None))
                .build(k)
                .key("activity-journey-clear"),
        );
    }
    let densities: Vec<String> = Density::ALL
        .iter()
        .map(|d| i18n::display(&format!("view.friends_locations.density_options.{}", d.key())))
        .collect();
    let at = Density::ALL.iter().position(|d| *d == slice.prefs.density);
    bar.child(rune::spacer()).child(
        SegmentedControl::new(&densities, at)
            .label(i18n::display("view.feed.columns.density"))
            .fit()
            .on_pick(|s: &mut State, i, _tx: &mut Tx| {
                if let Some(density) = Density::ALL.get(i) {
                    control::set_density(s, *density);
                }
            })
            .build(k)
            .key("activity-density"),
    )
}
