//! What each cell of the friend table shows.

use rune::{Color, El, SurfaceFit, el, row, text};
use rune_kit::{Cell, Checkbox, IconButton, IconButtonVariant, Kit};

use super::row::Row;
use crate::features::people::colour::name_colour;
use crate::state::State;
use crate::store::Presence;
use crate::ui::{self, icons};

const EMPTY: &str = "—";

/// The kit colours the cells need, copied out so the table's closure can keep them.
#[derive(Clone)]
pub struct Cells {
    pub(super) k: Kit,
}

impl Cells {
    pub fn new(k: &Kit) -> Self {
        Self { k: k.clone() }
    }

    pub fn cell(&self, s: &State, at: usize, column: &str) -> Cell {
        let list = &s.features.people.list;
        let Some(friend) = list.row(at) else { return Cell::text("") };
        let or_dash = |value: String| {
            if value.is_empty() { Cell::text(EMPTY).muted() } else { Cell::text(value) }
        };
        let count = |n: i64| or_dash(if n > 0 { n.to_string() } else { String::new() });
        let when = |value: &str| {
            or_dash(crate::features::people::host::when(value))
        };
        match column {
            "bulkSelect" => Cell::el(self.check(s, friend)),
            "friendNumber" => {
                Cell::text(if friend.number > 0 { friend.number.to_string() } else { String::new() })
                    .muted()
            }
            "avatar" => Cell::el(self.face(s, friend, 24.0)),
            "displayName" => {
                let cell = Cell::text(friend.name.clone());
                if s.features.people.prefs.random_colours {
                    let style = &s.features.people.prefs.colour_style;
                    cell.color(crate::ui::contrast::on_page(name_colour(&friend.id, s.dark, style), &self.k))
                } else {
                    cell
                }
            }
            "rank" => {
                let colors = s.features.people.prefs.trust_colors.as_ref();
                let hex = crate::trust::trust_color_for(Some(&friend.trust_user), colors);
                let cell = Cell::text(friend.trust.clone());
                match crate::ui::contrast::hex_on_page(&hex, &self.k) {
                    Some(color) => cell.color(color),
                    None => cell,
                }
            }
            "status" => Cell::el(self.status(friend)),
            "language" => Cell::el(crate::ui::language_flags(&self.k, friend.languages.iter().map(|(code, _)| code))),
            "bioLink" => Cell::el(self.links(friend)),
            "joinCount" => count(friend.stats.joins),
            "timeTogether" => or_dash(duration(friend.stats.time)),
            "lastSeen" => when(&friend.stats.last_seen),
            "mutualFriends" if friend.stats.mutual <= 0 && !friend.stats.mutual_opted_out => {
                Cell::text(EMPTY).muted()
            },
            "mutualFriends" => Cell::el(self.mutual(friend)),
            "lastActivity" => when(&friend.last_activity),
            "lastLogin" => when(&friend.last_login),
            "dateJoined" => or_dash(crate::i18n::moment::written_day(&friend.date_joined)),
            "unfriend" => Cell::el(self.unfriend(s, friend)),
            _ => Cell::text(""),
        }
    }

    pub(super) fn check(&self, s: &State, friend: &Row) -> El {
        let list = &s.features.people.list;
        let id = friend.id.clone();
        Checkbox::new(list.selected.contains(&friend.id))
            .label(crate::i18n::t("ui.favorites.select_item", "Select {name}").replace("{name}", &friend.name))
            .hide_label()
            .disabled(list.busy.contains(&friend.id))
            .on_toggle(move |s: &mut State| super::toggle_selected(s, &id))
            .build(&self.k)
            .key(format!("check-{}", friend.id))
    }

    pub(super) fn face(&self, s: &State, friend: &Row, size: f32) -> El {
        match s.ui.images.get(&s.backend, &friend.icon, size) {
            Some(pixels) => el().size(size, size).radius(size / 2.0).pixels_fit(&pixels, SurfaceFit::Fill),
            None => el().size(size, size).radius(size / 2.0).fill(self.k.c.surface_raised).center().child(
                text(friend.name.chars().next().unwrap_or('?').to_uppercase().to_string())
                    .font(self.k.ty.small)
                    .color(self.k.c.text_muted),
            ),
        }
    }

    fn status(&self, friend: &Row) -> El {
        let color = match friend.presence {
            Presence::Offline => Color::TRANSPARENT,
            _ => ui::status_color(&friend.status),
        };
        row()
            .gap(8.0)
            .items_center()
            .child(el().size(9.0, 9.0).radius(4.5).fill(color).border(1.0, self.k.c.border_strong))
            .child(
                text(friend.status_text.clone())
                    .font(self.k.ty.ui)
                    .color(self.k.c.text_base)
                    .truncate()
                    .grow(1.0)
                    .w(0.0),
            )
            .w_full()
    }

    fn links(&self, friend: &Row) -> El {
        row().gap(2.0).children(friend.bio_links.iter().enumerate().map(|(n, link)| {
            let url = link.clone();
            IconButton::new(&icons::EXTERNAL_LINK)
                .variant(IconButtonVariant::GhostMuted)
                .label(crate::i18n::display_with("accessibility.open_link", &[("link", link)]))
                .help(link.clone())
                .on_press_tx(move |s: &mut State, tx| {
                    if let Err(error) = tx.open_url(&url) {
                        s.ui.toasts.error(crate::i18n::t("ui.people.link_failed", "The link could not be opened: {error}").replace("{error}", &format!("{error:?}")));
                    }
                })
                .build(&self.k)
                .key(format!("link-{}-{n}", friend.id))
        }))
    }

    fn mutual(&self, friend: &Row) -> El {
        let count = friend.stats.mutual;
        let mut cell = row().gap(4.0).items_center();
        if count > 0 {
            cell = cell.child(text(crate::i18n::number(count)).font(self.k.ty.ui).color(self.k.c.text_base));
        }
        if friend.stats.mutual_opted_out {
            let why = crate::i18n::display("table.friendList.mutualOptedOut");
            cell = cell.child(
                el().key(format!("optout-{}", friend.id))
                    .label(why.clone())
                    .help(why)
                    .child(rune::icon(&icons::EYE_OFF, 14.0).color(self.k.c.icon_muted)),
            );
        }
        cell
    }

    fn unfriend(&self, s: &State, friend: &Row) -> El {
        let id = friend.id.clone();
        let label = crate::i18n::t("ui.people.unfriend_name", "Unfriend {name}").replace("{name}", &friend.name);
        IconButton::new(&icons::USER_MINUS)
            .variant(IconButtonVariant::GhostMuted)
            .label(label)
            .help(crate::i18n::display("table.friendList.unfriend"))
            .disabled(s.features.people.list.busy.contains(&friend.id) || s.store.me().is_empty())
            .on_press(move |s: &mut State| super::actions::ask_unfriend(s, &id))
            .build(&self.k)
            .key(format!("unfriend-{}", friend.id))
    }
}

/// Empty when no time was spent.
pub fn duration(millis: i64) -> String {
    if millis <= 0 { String::new() } else { crate::i18n::duration::text(millis) }
}
