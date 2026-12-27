//! Groups: the ones you are in, their event calendar and the moderation desk.
//!
//! Ported from `src/features/my-groups`, `src/features/group-moderation` and the
//! group dialogs under `src/components/hosts/tools-dialogs`.

pub(crate) mod host;
pub mod calendar;
mod demo;
pub mod mine;
pub mod moderate;
#[cfg(test)]
mod tests;
pub mod widgets;

use rune::{El, Tx, col, el};
use rune_kit::Kit;

use super::Feature;
pub use demo::{demo, scene};
use crate::backend::events::Event;
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui;
use widgets::choices;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The My groups page shows the calendar instead of the list.
    pub on_calendar: bool,
    pub mine: mine::Mine,
    pub calendar: calendar::Calendar,
    pub moderate: moderate::Moderate,
    pub reports: moderate::reports::Reports,
}

pub static FEATURE: Feature = Feature {
    page,
    actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("groups")
};

/// Shows the group calendar, on today.
pub fn open_calendar(s: &mut State, tx: &mut Tx) {
    s.features.groups.on_calendar = true;
    s.ui.open = None;
    calendar::load::open(s);
    s.features.groups.calendar.selected = calendar::today();
    crate::shell::go(s, Route::MyGroups, tx);
}

fn switch(s: &State, k: &Kit) -> El {
    let labels = [
        i18n::display("dialog.user.groups.header"),
        i18n::display("view.tools.group.calendar"),
    ];
    let current = Some(usize::from(s.features.groups.on_calendar));
    choices(k, "groups-switch", labels.into(), current, |s, at, _| {
            s.features.groups.on_calendar = at == 1;
            s.ui.open = None;
            if at == 1 {
                calendar::load::open(s);
            }
    })
}

fn my_groups(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut bar = vec![switch(s, k)];
    let content = if s.features.groups.on_calendar {
        // A line between two rows of chips would hang at the end of the first.
        if crate::shell::page_width(s) >= calendar::view::TWO_LINES {
            bar.push(el().w(1.0).h(18.0).fill(k.c.border_muted));
        }
        bar.extend(calendar::view::bar(s, k));
        col().key("my-groups-calendar").w_full().h_full().min_h(0.0).child(calendar::view::content(s, k, layer))
    } else {
        bar.extend(mine::view::bar(s, k, layer));
        col().key("my-groups-list-page").w_full().h_full().min_h(0.0).child(mine::view::content(s, k, layer))
    };
    let body = col().w_full().h_full().min_h(0.0).child(content);
    ui::page("my-groups", Some(ui::filter_bar(bar).flex_wrap()), body)
}

/// The catalog opens its tools by naming them; this takes over from there.
fn redirect(open: fn(&mut State, &mut Tx)) -> El {
    el().key("groups-redirect").size(0.0, 0.0).on_mount(move |s: &mut State, tx| {
        s.ui.open = None;
        open(s, tx);
    })
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    moderate::import::dialog(s, k, layer);
    moderate::logs_view::export_dialog(s, k, layer);
    match s.ui.open.as_deref() {
        Some("tool:group-calendar") => layer.push(redirect(open_calendar)),
        Some("tool:my-groups") => layer.push(redirect(|s, tx| {
            s.features.groups.on_calendar = false;
            crate::shell::go(s, Route::MyGroups, tx);
        })),
        Some("tool:group-moderation") => {
            layer.push(redirect(|s, tx| crate::shell::go(s, Route::GroupModeration, tx)));
        }
        Some(moderate::reports::DIALOG) => {
            let load = el().key("reports-load").size(0.0, 0.0).on_mount(|s: &mut State, _| {
                // Filters and "Load more" ask again themselves.
                if s.features.groups.reports.load == crate::store::Load::Idle {
                    moderate::reports::load(s, false);
                }
            });
            layer.push(load);
            moderate::reports::dialog(s, k, layer);
        }
        _ => {}
    }
}

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    match route {
        Route::MyGroups => Some(my_groups(s, k, layer)),
        Route::GroupModeration => {
            let content = moderate::view::content(s, k, layer);
            Some(ui::page("group-moderation", None, content))
        }
        _ => None,
    }
}

/// Asks again for what the page shows: for My groups the list, the month or the found events.
fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Vec<El> {
    match route {
        Route::MyGroups => {}
        Route::GroupModeration => return vec![moderate::view::refresh(s, k)],
        _ => return Vec::new(),
    }
    let groups = &s.features.groups;
    let discovers = groups.calendar.view == calendar::View::Discover;
    let load = match (groups.on_calendar, discovers) {
        (false, _) => &groups.mine.load,
        (true, false) => &groups.calendar.load,
        (true, true) => &groups.calendar.discover.load,
    };
    vec![ui::refresh_button(k, "my-groups-refresh", *load == Load::Loading, |s, _| {
        let groups = &s.features.groups;
        if !groups.on_calendar {
            mine::load::reload(s);
        } else if groups.calendar.view == calendar::View::Discover {
            calendar::load::discover(s, false);
        } else {
            calendar::load::month(s);
        }
    })]
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    match route {
        Route::MyGroups => {
            mine::load::open(s);
            if s.features.groups.on_calendar {
                calendar::load::open(s);
            }
        }
        Route::GroupModeration => moderate::load::open(s),
        _ => {}
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    match event.name.as_str() {
        "groupMembershipBatchProgress" => mine::actions::progress(s, &event.payload),
        "groupModerationBatchProgress" => moderate::actions::progress(s, &event.payload),
        "groupBanImportStatus" => moderate::import::apply(s, &event.payload),
        // Another account's rows must never be acted on.
        "authenticatedSessionProjection" => {
            let me = s.store.me();
            if s.features.groups.mine.owner != me {
                s.features.groups = Slice::default();
            }
        }
        _ => {}
    }
}
