//! Mutual friends, groups, worlds, favourite worlds and avatars.

use rune::{El, SurfaceFit, col, el, icon, row, text};
use rune_kit::{Kit, Spinner};
use serde_json::Value;

use super::lists::{self, Tab};
use super::load::is_me;
use super::model::{array, first, flag, number, text as field};
use super::tabs::{self, more, note, refresh, search, select};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

/// VRChat's stand-in for a mutual friend who does not share.
const UNDISCLOSED: &str = "usr_00000000-0000-0000-0000-000000000000";

/// One row: a picture, a name, one line about it. A press opens it.
pub(super) fn entry(
    s: &State,
    k: &Kit,
    key: String,
    picture: &str,
    round: bool,
    name: &str,
    detail: &str,
    marks: Vec<&'static rune::Icon>,
    open: Option<(Kind, String)>,
) -> El {
    let radius = if round { 16.0 } else { 6.0 };
    let face = match s.ui.images.get(&s.backend, picture, 32.0) {
        Some(pixels) => el().size(32.0, 32.0).radius(radius).pixels_fit(&pixels, SurfaceFit::Fill),
        None => el().size(32.0, 32.0).radius(radius).fill(k.c.surface_raised),
    };
    let title = name.to_owned();
    let row = row()
        .key(key)
        .w_full()
        .h(44.0)
        .px(6.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .child(face)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(title.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(detail.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .children(marks.into_iter().map(|mark| icon(mark, 14.0).color(k.c.icon_faint)));
    match open {
        Some((kind, id)) => row
            .role("button")
            .label(title.clone())
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, kind, &id, &title, tx)),
        None => row,
    }
}

/// The frame every remote list is drawn in.
fn framed(
    s: &State,
    k: &Kit,
    tab: Tab,
    placeholder: &str,
    controls: Vec<El>,
    content: impl FnOnce(Vec<Value>) -> El,
) -> El {
    let lists_state = &s.features.profile.lists;
    let data = lists_state.get(tab);
    let load = data.map_or(Load::Idle, |data| data.load.clone());
    let have = data.is_some_and(|data| !data.rows.is_empty());
    let busy = load == Load::Loading && have;
    let toolbar = row()
        .key("tab-toolbar")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .children(controls)
        .children(busy.then(|| Spinner::new().build(k)))
        .child(rune::spacer())
        .child(refresh(k, tab));
    let waiting = tabs::waiting(k, &load, have, move |s, tx| super::fetch::fetch(s, tab, tx));
    let body = match waiting {
        Some(waiting) => waiting,
        None => {
            let rows = lists::visible(s, tab);
            if rows.is_empty() {
                note(k, &i18n::display("common.no_data"))
            } else {
                let (total, limit) = (rows.len(), lists_state.limit(tab));
                let shown: Vec<Value> = rows.into_iter().take(limit).collect();
                col()
                    .w_full()
                    .gap(2.0)
                    .child(content(shown))
                    .children(more(k, tab, total, limit))
            }
        }
    };
    col().w_full().gap(8.0).child(search(s, k, tab, placeholder)).child(toolbar).child(body)
}

pub(super) fn mutual(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let sort = select(
        s,
        k,
        layer,
        "profile-mutual-sort",
        s.features.profile.lists.mutual_sort,
        ["alphabetical", "lastActive", "friendOrder"]
            .into_iter()
            .zip(["alphabetical", "last_active", "friend_order"])
            .map(|(value, key)| {
                (value, i18n::display(&format!("dialog.user.mutual_friends.sorting.{key}")))
            })
            .collect(),
        |s, value, _tx| s.features.profile.lists.mutual_sort = value,
    );
    let placeholder = i18n::display("dialog.user.action.search_mutual_friends");
    framed(s, k, Tab::Mutual, &placeholder, vec![sort], |rows| {
        col().w_full().children(rows.iter().enumerate().map(|(index, row)| {
            let id = field(row, "id");
            let friend = s.store.roster.friends.get(id);
            let hidden = id == UNDISCLOSED;
            let name = if hidden {
                i18n::t("ui.profile.undisclosed", "Someone who does not share")
            } else {
                lists::name_of(row).to_owned()
            };
            let detail = friend.map_or_else(
                || field(row, "statusDescription").to_owned(),
                super::head::friend_whereabouts,
            );
            let picture = friend.map_or_else(|| super::model::picture(row), |f| f.icon_url.as_str());
            let open = (!hidden && !id.is_empty()).then(|| (Kind::User, id.to_owned()));
            entry(s, k, format!("mutual-{index}-{id}"), picture, true, &name, &detail, vec![], open)
        }))
    })
}

fn owns(group: &Value, user: &str) -> bool {
    first(group, &["ownerId", "owner_id"]) == user
}

fn group_entry(s: &State, k: &Kit, group: &Value, me: bool) -> El {
    let id = lists::group_id(group);
    let mut marks = Vec::new();
    if owns(group, &s.features.profile.id) {
        marks.push(&icons::USER_STAR);
    }
    if !me && flag(group, "mutualGroup") {
        marks.push(&icons::LINK);
    }
    if flag(group, "isRepresenting") {
        marks.push(&icons::TAG);
    }
    match first(group, &["memberVisibility", "visibility"]) {
        "friends" => marks.push(&icons::USERS),
        "hidden" => marks.push(&icons::EYE_OFF),
        _ => {}
    }
    let members = usize::try_from(number(group, "memberCount")).unwrap_or(0);
    let detail = i18n::display_with(
        "host.tools_dialogs.group_moderation.member_count",
        &[("count", &members.to_string())],
    );
    let picture = first(group, &["iconUrl", "thumbnailImageUrl", "imageUrl"]);
    let open = (!id.is_empty()).then(|| (Kind::Group, id.to_owned()));
    entry(s, k, format!("group-{id}"), picture, false, lists::name_of(group), &detail, marks, open)
}

pub(super) fn groups(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let me = is_me(s);
    let mut options = vec![
        ("alphabetical", i18n::display("dialog.user.groups.sorting.alphabetical")),
        ("members", i18n::display("dialog.user.groups.sorting.members")),
    ];
    if me {
        options.push(("inGame", i18n::display("dialog.user.groups.sorting.in_game")));
    }
    let sort = select(s, k, layer, "profile-group-sort", lists::group_sort(s), options, |s, v, _| {
        s.features.profile.lists.group_sort = v;
    });
    let mut controls = vec![sort];
    if me {
        controls.push(
            rune_kit::IconButton::new(&icons::SETTINGS)
                .label(i18n::display("dialog.user.groups.manage"))
                .help(i18n::display("dialog.user.groups.manage"))
                .on_press_tx(|s: &mut State, tx| {
                    crate::shell::go(s, crate::state::Route::Tools, tx);
                    s.ui.open = Some("tool:my-groups".to_owned());
                })
                .build(k)
                .key("manage-groups"),
        );
    }
    let placeholder = i18n::display("dialog.user.action.search_groups");
    let searching = !s.features.profile.lists.query(Tab::Groups).is_empty();
    framed(s, k, Tab::Groups, &placeholder, controls, |rows| {
        if searching {
            return col().w_full().children(rows.iter().map(|g| group_entry(s, k, g, me)));
        }
        let user = s.features.profile.id.as_str();
        let own: Vec<&Value> = rows.iter().filter(|g| owns(g, user)).collect();
        let mutual: Vec<&Value> =
            rows.iter().filter(|g| !me && flag(g, "mutualGroup")).collect();
        let rest: Vec<&Value> = rows
            .iter()
            .filter(|g| !owns(g, user) && (me || !flag(g, "mutualGroup")))
            .collect();
        let sections = [
            ("dialog.user.groups.own_groups", own),
            ("dialog.user.groups.mutual_groups", mutual),
            ("dialog.user.groups.groups", rest),
        ];
        col().w_full().children(sections.into_iter().filter(|(_, rows)| !rows.is_empty()).map(
            |(title, rows)| {
                let title = format!("{} · {}", i18n::display(title), rows.len());
                crate::ui::section(
                    k,
                    &title,
                    rows.into_iter().map(|g| group_entry(s, k, g, me)),
                )
                .pb(8.0)
            },
        ))
    })
}

fn world_entry(s: &State, k: &Kit, world: &Value, index: usize) -> El {
    let id = field(world, "id");
    let people = number(world, "occupants");
    let mut detail = field(world, "authorName").to_owned();
    if people > 0 {
        detail = format!("{people} {} · {detail}", i18n::t("ui.profile.people", "people"));
    }
    let picture = first(world, &["thumbnailImageUrl", "imageUrl"]);
    let mut marks = Vec::new();
    if field(world, "releaseStatus") == "private" {
        marks.push(&icons::LOCK);
    }
    let open = id.starts_with("wrld_").then(|| (Kind::World, id.to_owned()));
    let key = format!("world-{index}-{id}");
    entry(s, k, key, picture, false, lists::name_of(world), &detail, marks, open)
}

/// Two columns on a full page, one in the dock.
fn grid(wide: bool, items: Vec<El>) -> El {
    if wide {
        row().w_full().flex_wrap().gap(2.0).children(items.into_iter().map(|item| item.w(320.0)))
    } else {
        col().w_full().children(items)
    }
}

pub(super) fn worlds(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let sort = select(
        s,
        k,
        layer,
        "profile-world-sort",
        s.features.profile.lists.world_sort,
        ["name", "updated", "created", "favorites", "popularity"]
            .into_iter()
            .map(|v| (v, i18n::display(&format!("dialog.user.worlds.sorting.{v}"))))
            .collect(),
        |s, value, tx| {
            s.features.profile.lists.world_sort = value;
            super::fetch::fetch(s, Tab::Worlds, tx);
        },
    );
    let ascending = s.features.profile.lists.world_ascending;
    let order_key = if ascending {
        "dialog.user.worlds.order.ascending"
    } else {
        "dialog.user.worlds.order.descending"
    };
    let order = crate::ui::chip(k, "world-order", &i18n::display(order_key), false, |s, tx| {
        s.features.profile.lists.world_ascending ^= true;
        super::fetch::fetch(s, Tab::Worlds, tx);
    });
    let placeholder = i18n::display("dialog.user.action.search_worlds");
    framed(s, k, Tab::Worlds, &placeholder, vec![sort, order], |rows| {
        grid(wide, rows.iter().enumerate().map(|(i, w)| world_entry(s, k, w, i)).collect())
    })
}

pub(super) fn favorite_worlds(s: &State, k: &Kit, wide: bool) -> El {
    let state = &s.features.profile.lists;
    let searching = !state.query(Tab::FavoriteWorlds).is_empty();
    let loaded = state.get(Tab::FavoriteWorlds).filter(|data| data.load == Load::Ready);
    let mut controls = Vec::new();
    if let (false, Some(data)) = (searching, loaded) {
        let chosen = state.favorite_group.as_str();
        let all = i18n::t("ui.profile.all_groups", "All");
        controls.push(crate::ui::chip(k, "fav-group-all", &all, chosen.is_empty(), |s, _| {
            s.features.profile.lists.favorite_group.clear();
        }));
        for group in &state.favorite_groups {
            let tag = field(group, "name").to_owned();
            let count = data.rows.iter().filter(|w| field(w, "$favoriteGroupKey") == tag).count();
            let mut label = format!("{} {count}", first(group, &["displayName", "name"]));
            if !["", "public"].contains(&field(group, "visibility")) {
                label = format!("{label} ({})", field(group, "visibility"));
            }
            let on = chosen == tag;
            controls.push(crate::ui::chip(k, &format!("fav-group-{tag}"), &label, on, move |s, _| {
                s.features.profile.lists.favorite_group.clone_from(&tag);
            }));
        }
    }
    let placeholder = i18n::display("dialog.user.action.search_favorite_worlds");
    framed(s, k, Tab::FavoriteWorlds, &placeholder, controls, |rows| {
        grid(wide, rows.iter().enumerate().map(|(i, w)| world_entry(s, k, w, i)).collect())
    })
}

pub(super) fn avatars(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let me = is_me(s);
    let mut controls = Vec::new();
    if me {
        let sort = select(
            s,
            k,
            layer,
            "profile-avatar-sort",
            super::fetch::avatar_sort(s),
            [("name", "name"), ("update", "update"), ("createdAt", "uploaded")]
                .into_iter()
                .map(|(v, key)| {
                    (v, i18n::display(&format!("dialog.user.avatars.sort_by_{key}")))
                })
                .collect(),
            |s, value, _tx| {
                s.features.profile.lists.avatar_sort = value;
                super::prefs::save(s, "UserDialogAvatarSort", value.to_owned());
            },
        );
        controls.push(sort);
        // Licensed avatars come from the store; asking is how to learn there are some.
        for release in ["all", "public", "private", "licensed"] {
            let on = s.features.profile.lists.release == release;
            let label = i18n::display(&format!("dialog.user.avatars.{release}"));
            controls.push(crate::ui::chip(k, &format!("release-{release}"), &label, on, move |s, tx| {
                super::fetch::set_release(s, release, tx);
            }));
        }
    }
    let placeholder = i18n::display("dialog.user.action.search_avatars");
    let current = array(&s.features.profile.user, "").len();
    let _ = current;
    framed(s, k, Tab::Avatars, &placeholder, controls, |rows| {
        let items = rows.iter().enumerate().map(|(index, avatar)| {
            let id = field(avatar, "id");
            let detail = first(avatar, &["authorName", "releaseStatus", "description"]);
            let picture = first(avatar, &["thumbnailImageUrl", "imageUrl"]);
            let mut marks = Vec::new();
            if field(avatar, "releaseStatus") == "private" {
                marks.push(&icons::LOCK);
            }
            let open = id.starts_with("avtr_").then(|| (Kind::Avatar, id.to_owned()));
            let key = format!("avatar-{index}-{id}");
            entry(s, k, key, picture, false, lists::name_of(avatar), detail, marks, open)
        });
        grid(wide, items.collect())
    })
}
