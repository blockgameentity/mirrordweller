//! What is embedded in the picture: where, who took it, who was there.

use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::model;
use crate::entitydialog::Kind;
use crate::i18n::display;
use crate::state::State;
use crate::ui::{self, icons};

fn heading(k: &Kit, label: String) -> El {
    text(label).font(k.ty.small_medium).color(k.c.text_faint).pt(12.0).pb(2.0)
}

fn line(k: &Kit, value: String) -> El {
    text(value).font(k.ty.ui).color(k.c.text_base).wrap()
}

fn link(
    k: &Kit,
    key: String,
    picture: &'static rune::Icon,
    label: String,
    kind: Kind,
    id: String,
) -> El {
    let title = label.clone();
    Button::new(label)
        .icon(picture)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, kind, &id, &title, tx))
        .build(k)
        .key(key)
        .self_start()
}

pub fn view(s: &State, k: &Kit) -> El {
    let detail = &s.features.media.detail;
    let mut panel = col()
        .key("viewer-details-panel")
        .px(16.0)
        .pb(12.0)
        .gap(2.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    let Some(meta) = &detail.meta else {
        return if detail.loading {
            panel.child(Spinner::new().build(k))
        } else {
            panel.child(ui::empty(
                k,
                &icons::INFO,
                &display("view.tools.empty.no_screenshot_selected"),
                &display(
                    "view.tools.action.load_a_screenshot_to_inspect_embedded_world_player_and_file_metadata",
                ),
                None,
            ))
        };
    };
    if !meta.error.is_empty() {
        panel = panel.child(text(meta.error.clone()).font(k.ty.small).color(k.c.danger.fg).wrap());
    }

    panel = panel.child(heading(k, display("dialog.screenshot_metadata.section_location")));
    let world_name = if meta.world_name.is_empty() {
        "\u{2014}".to_owned()
    } else {
        meta.world_name.clone()
    };
    if meta.world_id.is_empty() {
        panel = panel.child(line(k, world_name));
    } else {
        panel = panel.child(link(
            k,
            "viewer-world".into(),
            &icons::GLOBE,
            world_name,
            Kind::World,
            meta.world_id.clone(),
        ));
        panel = panel.children(super::menu::instance(s, k, meta));
    }
    if !meta.author_id.is_empty() {
        let name = if meta.author_name.is_empty() {
            meta.author_id.clone()
        } else {
            meta.author_name.clone()
        };
        panel = panel.child(link(
            k,
            "viewer-author".into(),
            &icons::CAMERA,
            name,
            Kind::User,
            meta.author_id.clone(),
        ));
    } else if !meta.author_name.is_empty() {
        panel = panel.child(line(k, meta.author_name.clone()));
    }

    panel = panel.child(heading(
        k,
        format!(
            "{} ({})",
            display("dialog.screenshot_metadata.section_players"),
            meta.players.len()
        ),
    ));
    if meta.players.is_empty() {
        panel = panel.child(
            text(display("view.tools.empty.no_player_metadata"))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    let mut people = row().w_full().gap(4.0).flex_wrap();
    for (at, (id, name)) in meta.players.iter().enumerate() {
        let label = [name, id]
            .into_iter()
            .find(|each| !each.is_empty())
            .cloned()
            .unwrap_or_else(|| display("dialog.screenshot_metadata.unknown_player"));
        people = people.child(if id.is_empty() {
            text(label).font(k.ty.small).color(k.c.text_muted).px(6.0).py(3.0)
        } else {
            link(k, format!("viewer-player-{at}"), &icons::USER, label, Kind::User, id.clone())
        });
    }
    panel = panel.child(people);

    let facts = [meta.resolution.clone(), model::bytes(meta.size)]
        .into_iter()
        .filter(|fact| !fact.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    panel = panel
        .child(heading(k, display("dialog.screenshot_metadata.section_file_info")))
        .child(line(k, model::date_time(meta.taken_ms)))
        .child(line(k, facts))
        .child(text(meta.name.clone()).font(k.ty.small).color(k.c.text_muted).wrap());
    if !meta.note.is_empty() {
        panel = panel
            .child(heading(k, display("dialog.screenshot_metadata.section_note")))
            .child(line(k, meta.note.clone()));
    }
    if !meta.application.is_empty() {
        panel = panel
            .child(heading(k, display("dialog.screenshot_metadata.source")))
            .child(line(k, meta.application.clone()));
    }
    panel
}
