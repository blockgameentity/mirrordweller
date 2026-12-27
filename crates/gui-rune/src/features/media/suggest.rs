//! The people and worlds offered while typing a search.

use super::search::{Kind, PEOPLE_LIMIT, WORLD_LIMIT, add, submit};
use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Kit};
use crate::i18n::{display, display_with};
use crate::state::State;
use crate::ui::icons;

fn suggestion(
    k: &Kit,
    key: String,
    picture: &'static rune::Icon,
    label: String,
    count: Option<i64>,
    focusable: bool,
    pick: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .w_full()
        .h(30.0)
        
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.surface_raised)
        .focusable(focusable)
        .child(rune::icon(picture, 14.0).color(k.c.icon_faint))
        .child(text(label).font(k.ty.ui).color(k.c.text_base).truncate().grow(1.0).min_w(0.0))
        .children(count.map(|count| text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_faint)))
        .on_press(pick)
}

/// `focusable` lets the keyboard walk the rows, in the list the chevron opens.
pub fn suggestions(s: &State, k: &Kit, focusable: bool) -> El {
    let media = &s.features.media;
    let draft = media.search.draft.text.trim();
    let wanted = draft.to_lowercase();
    let mut list = col()
        .key("media-suggestions")
        .w(320.0)
        .max_h(360.0)
        .scroll(ScrollSpec::default());
    if !draft.is_empty() {
        list = list.child(suggestion(
            k,
            "suggest-text".into(),
            &icons::SEARCH,
            display_with("dialog.screenshot_metadata.search_text", &[("query", draft)]),
            None,
            focusable,
            submit,
        ));
    }
    let mut found = false;
    for (kind, facets, scope, limit, title) in [
        (
            Kind::Person,
            &media.library.people,
            &media.search.scope.people,
            PEOPLE_LIMIT,
            "dialog.screenshot_metadata.section_players",
        ),
        (
            Kind::World,
            &media.library.worlds,
            &media.search.scope.worlds,
            WORLD_LIMIT,
            "dialog.screenshot_metadata.section_location",
        ),
    ] {
        let mut picks = facets
            .iter()
            .filter(|facet| {
                !scope.contains(&facet.id) && facet.name.to_lowercase().contains(&wanted)
            })
            .take(limit)
            .peekable();
        if picks.peek().is_none() {
            continue;
        }
        found = true;
        list = list.child(
            text(display(title)).font(k.ty.small_medium).color(k.c.text_faint).px(8.0).pt(8.0).pb(2.0),
        );
        for facet in picks {
            let id = facet.id.clone();
            let picture = match kind {
                Kind::Person => &icons::USER,
                Kind::World => &icons::GLOBE,
            };
            list = list.child(suggestion(
                k,
                format!("suggest-{}", facet.id),
                picture,
                facet.name.clone(),
                Some(facet.count),
                focusable,
                move |s| add(s, kind, &id),
            ));
        }
    }
    if !found && draft.is_empty() {
        list = list.child(
            text(display("dialog.screenshot_metadata.no_candidates"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .px(8.0)
                .py(6.0),
        );
    }
    list
}

