//! The instance invite dialog.

use rune::{col, row, spacer, text, El, ScrollSpec, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Menu, MenuItem, Spinner, TextInput};

use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

use super::{common, invite};

const MENU: &str = "invite-groups";

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(dialog) = &s.features.invites.invite else { return };
    let people = invite::candidates(s, &dialog.query.text);
    let groups = invite::groups(s);
    let busy = dialog.sending;

    let me = s.store.me().to_owned();
    let mut quick = row().w_full().gap(6.0).flex_wrap();
    if !me.is_empty() {
        quick = quick.child(
            Button::new(i18n::display("dialog.invite.add_self"))
                .icon(&icons::PLUS)
                .variant(ButtonVariant::Neutral)
                .disabled(busy)
                .on_press(move |s: &mut State| invite::add(s, std::slice::from_ref(&me)))
                .build(k)
                .key("invite-self"),
        );
    }
    if !dialog.here.is_empty() {
        let here = dialog.here.clone();
        quick = quick.child(
            Button::new(i18n::display("dialog.invite.add_friends_in_instance"))
                .icon(&icons::PLUS)
                .variant(ButtonVariant::Neutral)
                .disabled(busy)
                .on_press(move |s: &mut State| invite::add(s, &here))
                .build(k)
                .key("invite-here"),
        );
    }
    if !groups.is_empty() {
        let mut menu = Menu::new(MENU)
            .trigger(
                Button::new(i18n::display("dialog.invite.add_favorite_friends"))
                    .icon(&icons::PLUS)
                    .variant(ButtonVariant::Neutral)
                    .disabled(busy)
                    .on_press(|s: &mut State| s.ui.toggle(MENU))
                    .build(k)
                    .key("invite-groups-button"),
            )
            .open(s.ui.is_open(MENU))
            .on_close(|s: &mut State| s.ui.open = None);
        for (label, ids) in groups {
            menu = menu.item(MenuItem::new(label).icon(&icons::USERS).on_select_tx(
                move |s: &mut State, _tx: &mut Tx| {
                    s.ui.open = None;
                    invite::add(s, &ids);
                },
            ));
        }
        quick = quick.child(menu.build(k, layer));
    }

    let count = people.len();
    let list = if count == 0 {
        col().w_full().h(240.0).child(ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("dialog.invite.empty.no_online_friends"),
            &i18n::display(
                "dialog.invite.empty.no_selectable_online_friends_match_the_current_search",
            ),
            None,
        ))
    } else {
        let ids: Vec<String> = people.iter().map(|(id, _)| id.clone()).collect();
        col().key("invite-list").w_full().h(240.0).scroll(ScrollSpec::default()).child(
            col().key("invite-rows").w_full().growth(rune::GrowthSpec::default()).focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                count,
                36.0,
                move |_s: &State, i| ids[i].clone().into(),
                person(people, k.clone()),
            ),
        )
    };

    let chosen = dialog.selected.len();
    let label = i18n::display("dialog.invite.invite");
    let label = if chosen == 0 { label } else { format!("{label} ({chosen})") };
    let mut footer = row().w_full().gap(8.0).items_center();
    if busy {
        footer = footer.child(Spinner::new().build(k));
    }
    footer = footer
        .child(spacer())
        .child(
            Button::new(i18n::display("common.actions.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| s.features.invites.invite = None)
                .build(k)
                .key("invite-cancel"),
        )
        .child(
            Button::new(label)
                .variant(ButtonVariant::Contrast)
                .disabled(busy || chosen == 0)
                .on_press(invite::confirm)
                .build(k)
                .key("invite-send"),
        );

    let place = if dialog.world_name.is_empty() {
        dialog.location.clone()
    } else {
        let instance = common::concrete(&dialog.location)
            .map(|parsed| parsed.instance_name)
            .unwrap_or_default();
        format!("{} #{instance}", dialog.world_name)
    };
    Dialog::new("invite", i18n::display("dialog.invite.invite"))
        .open(true)
        .fit()
        .width(520.0)
        .description(i18n::display(
            "dialog.invite.description.choose_online_friends_to_invite_to_this_instance",
        ))
        .child(super::dialog_body(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .children(ui::location_flag(k, &dialog.location))
                        .child(text(place).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink()),
                )
                .child(quick)
                .child(
                    TextInput::new(&dialog.query)
                        .label(i18n::display("dialog.invite.action.search_online_friends"))
                        .placeholder(i18n::display("dialog.invite.action.search_online_friends"))
                        .leading_icon(&icons::SEARCH)
                        .on_edit(|s: &mut State| match s.features.invites.invite.as_mut() {
                            Some(dialog) => &mut dialog.query,
                            None => &mut s.side_panel_filter,
                        })
                        .build(k)
                        .key("invite-search")
                        .w_full(),
                )
                .child(list)
                .child(footer),
        ))
        .on_close(|s: &mut State| s.features.invites.invite = None)
        .build(k, layer);
}

fn person(people: Vec<(String, String)>, k: Kit) -> impl Fn(&State, usize) -> El + 'static {
    move |s: &State, i: usize| {
        let (id, name) = people[i].clone();
        let selected = s
            .features
            .invites
            .invite
            .as_ref()
            .is_some_and(|dialog| dialog.selected.contains(&id));
        let friend = s.store.roster.friends.get(&id);
        let myself = if friend.is_none() { crate::shell::myself(s).filter(|me| me.id == id) } else { None };
        let face = friend.or(myself.as_ref()).map_or_else(
            || rune::el().size(24.0, 24.0),
            |friend| ui::avatar(s, &k, friend, 24.0),
        );
        // An empty ring says that a row can be chosen, and more than one.
        let (mark, ink) = if selected { (&icons::CIRCLE_CHECK, k.c.icon_base) } else { (&icons::CIRCLE, k.c.icon_faint) };
        let groups = invite::groups(s);
        let mut labels = groups.iter().filter(|(_, ids)| ids.contains(&id)).map(|(l, _)| l);
        let badge = labels.next().map(|first| match labels.count() {
            0 => first.clone(),
            more => format!("{first} +{more}"),
        });
        let toggled = id.clone();
        row()
            .key(format!("invite-{id}"))
            .role("checkbox")
            .label(name.clone())
            .checked(selected)
            .w_full()
            .h(36.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| invite::toggle(s, &toggled))
            .child(face)
            .child(text(name).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate())
            .children(badge.map(|badge| text(badge).font(k.ty.small).color(k.c.text_faint)))
            .child(rune::icon(mark, 16.0).color(ink))
    }
}
