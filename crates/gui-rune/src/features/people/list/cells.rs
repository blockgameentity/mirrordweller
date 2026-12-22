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
    k: Kit,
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
            or_dash(crate::feedtime::exact_time((!value.is_empty()).then_some(value), true))
        };
        match column {
            "bulkSelect" => Cell::el(self.check(s, friend)),
            "friendNumber" => {
                Cell::text(if friend.number > 0 { friend.number.to_string() } else { String::new() })
                    .muted()
            }
            "avatar" => Cell::el(self.face(s, friend)),
            "displayName" => {
                let cell = Cell::text(friend.name.clone());
                if s.features.people.prefs.random_colours {
                    let style = &s.features.people.prefs.colour_style;
                    cell.color(name_colour(&friend.id, s.dark, style))
                } else {
                    cell
                }
            }
            "rank" => {
                let colors = s.features.people.prefs.trust_colors.as_ref();
                let hex = crate::trust::trust_color_for(Some(&friend.trust_user), colors);
                let cell = Cell::text(friend.trust.clone());
                match u32::from_str_radix(hex.trim_start_matches('#'), 16) {
                    Ok(value) => cell.color(ui::kit::rgb(value)),
                    Err(_) => cell,
                }
            }
            "status" => Cell::el(self.status(friend)),
            "language" => Cell::text(
                friend.languages.iter().map(|l| l.0.to_uppercase()).collect::<Vec<_>>().join(" "),
            )
            .muted(),
            "bioLink" => Cell::el(self.links(friend)),
            "joinCount" => count(friend.stats.joins),
            "timeTogether" => or_dash(duration(friend.stats.time)),
            "lastSeen" => when(&friend.stats.last_seen),
            "mutualFriends" => Cell::el(self.mutual(friend)),
            "lastActivity" => when(&friend.last_activity),
            "lastLogin" => when(&friend.last_login),
            "dateJoined" => or_dash(friend.date_joined.clone()),
            "unfriend" => Cell::el(self.unfriend(s, friend)),
            _ => Cell::text(""),
        }
    }

    fn check(&self, s: &State, friend: &Row) -> El {
        let list = &s.features.people.list;
        let id = friend.id.clone();
        Checkbox::new(list.selected.contains(&friend.id))
            .label(format!("Select {}", friend.name))
            .hide_label()
            .disabled(list.busy.contains(&friend.id))
            .on_toggle(move |s: &mut State| super::toggle_selected(s, &id))
            .build(&self.k)
            .key(format!("check-{}", friend.id))
    }

    fn face(&self, s: &State, friend: &Row) -> El {
        let size = 24.0;
        match s.ui.images.get(&s.backend, &friend.icon, size) {
            Some(pixels) => el().size(size, size).radius(12.0).pixels_fit(&pixels, SurfaceFit::Fill),
            None => el().size(size, size).radius(12.0).fill(self.k.c.surface_raised).center().child(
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
                .label(format!("Open {link}"))
                .help(link.clone())
                .on_press_tx(move |s: &mut State, tx| {
                    if let Err(error) = tx.open_url(&url) {
                        s.ui.toasts.error(format!("The link could not be opened: {error:?}"));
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
            cell = cell.child(text(count.to_string()).font(self.k.ty.ui).color(self.k.c.text_base));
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
        let label = format!("Unfriend {}", friend.name);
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

/// Seconds-precision is noise here: days, hours and minutes.
pub fn duration(millis: i64) -> String {
    let minutes = millis / 60_000;
    if millis <= 0 {
        return String::new();
    }
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{}m", minutes.max(1)),
        (0, _) => format!("{hours}h {minutes}m"),
        _ => format!("{days}d {hours}h"),
    }
}
