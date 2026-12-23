use rune::{Env, Runtime, Tx};
use serde_json::{json, Value};

use super::model::{self, LocalGroup, Src};
use super::{export, items, page, select, transfer};
use crate::backend::events::Event;
use crate::favorites::{Kind, SortValue};
use crate::state::{Route, State};
use crate::store::{Favorites, Load, Session};

fn snapshot() -> Value {
    json!({
        "favoriteWorldIds": ["wrld_b", "wrld_a"],
        "favoriteWorldGroups": [
            { "key": "world:worlds1", "name": "worlds1", "displayName": "Home", "count": 2, "capacity": 100, "visibility": "private" },
            { "key": "world:worlds2", "name": "worlds2", "displayName": "Full", "count": 1, "capacity": 1 },
        ],
        "favoritesSortOrder": ["wrld_b", "wrld_a"],
        "remoteFavoritesById": {
            "fvrt_a": { "id": "fvrt_a", "favoriteId": "wrld_a", "type": "world", "tags": ["worlds1"], "$groupKey": "world:worlds1" },
            "fvrt_b": { "id": "fvrt_b", "favoriteId": "wrld_b", "type": "world", "tags": ["worlds1"], "$groupKey": "world:worlds1" },
        },
    })
}

fn state() -> State {
    let mut s = State { signed_in: true, ..State::default() };
    s.store.session = Some(Session { user_id: "usr_me".into(), ..Session::default() });
    s.store.favorites = Favorites::from_snapshot(&snapshot(), 1);
    let slice = &mut s.features.favorites;
    slice.owner = "usr_me".into();
    slice.meta = model::Meta::read(&snapshot(), Some(1));
    slice.prefs.loaded = true;
    let local = &mut slice.local[Kind::World as usize];
    local.load = Load::Ready;
    local.groups = vec![LocalGroup { id: 7, name: "Later".into() }];
    local.members.insert("7".into(), vec!["wrld_c".into()]);
    for (id, name, tag) in
        [("wrld_a", "Alpha", "author_tag_chill"), ("wrld_b", "Beta", "author_tag_game")]
    {
        slice.details.by_id.insert(id.into(), json!({ "name": name, "tags": [tag] }));
        slice.details.requested.insert(id.into());
    }
    s
}

fn run(s: State, f: impl FnOnce(&mut State, &mut Tx) + 'static) -> State {
    let size = (1000.0, 700.0);
    let mut rt = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

fn titles(s: &State) -> Vec<String> {
    page::visible(s, Kind::World).into_iter().map(|item| item.title).collect()
}

#[test]
fn a_group_is_sorted_the_way_that_was_picked() {
    let mut s = state();
    s.route = Route::FavoriteWorlds;
    assert_eq!(titles(&s), ["Beta", "Alpha"]);
    s.features.favorites.prefs.sort[Kind::World as usize] = SortValue::Name;
    assert_eq!(titles(&s), ["Alpha", "Beta"]);
}

#[test]
fn search_looks_across_groups_and_needs_three_letters() {
    let mut s = state();
    let page = &mut s.features.favorites.pages[Kind::World as usize];
    page.search = rune::TextEdit::new("al".to_owned());
    assert_eq!(titles(&s).len(), 2);
    s.features.favorites.pages[1].search = rune::TextEdit::new("alph".to_owned());
    assert_eq!(titles(&s), ["Alpha"]);
    s.features.favorites.pages[1].by_tag = true;
    s.features.favorites.pages[1].search = rune::TextEdit::new("gam".to_owned());
    assert_eq!(titles(&s), ["Beta"]);
}

#[test]
fn a_remote_change_moves_the_counts_without_a_reload() {
    let added = json!({ "id": "fvrt_c", "favoriteId": "wrld_c", "type": "world", "tags": ["worlds2"] });
    let s = run(state(), move |s, tx| {
        for change in [
            json!({ "type": "remoteAdded", "favorite": added }),
            json!({ "type": "remoteRemoved", "objectId": "wrld_a" }),
        ] {
            let payload = json!({
                "ownerUserId": "usr_me", "kind": "world", "remote": true,
                "local": false, "changes": [change], "requiresRefresh": false,
            });
            let event = Event { name: "favoritesChanged".into(), payload };
            super::events::on_event(s, &event, tx);
        }
    });
    let favorites = &s.store.favorites;
    assert_eq!(favorites.world_ids, ["wrld_b", "wrld_c"]);
    assert_eq!((favorites.world_groups[0].count, favorites.world_groups[1].count), (1, 2));
}

#[test]
fn another_account_starts_empty() {
    let mut s = state();
    s.store.session = Some(Session { user_id: "usr_other".into(), ..Session::default() });
    let s = run(s, |s, tx| {
        let event = Event { name: "vrcStatus".into(), payload: json!({}) };
        super::events::on_event(s, &event, tx);
    });
    assert!(s.features.favorites.local[1].groups.is_empty());
}

#[test]
fn editing_loads_the_local_groups_and_moving_waits_for_the_answer() {
    let s = run(state(), |s, tx| {
        super::edit(s, Kind::World, "wrld_a", "Alpha", tx);
        super::edit::pick_remote(s, "world:worlds2");
        // A second tick while the first is on its way does nothing.
        super::edit::pick_remote(s, "world:worlds1");
    });
    assert!(s.features.favorites.edit.as_ref().is_some_and(|edit| edit.busy));
    assert_eq!(
        s.backend.calls(),
        ["app__favorite_local_snapshot", "app__favorite_cache_snapshot_persist", "app__favorite_add_remote"]
    );
}

#[test]
fn a_taken_local_group_name_is_refused() {
    let s = run(state(), |s, tx| {
        super::edit(s, Kind::World, "wrld_a", "Alpha", tx);
        if let Some(edit) = &mut s.features.favorites.edit {
            edit.new_group = rune::TextEdit::new(" Later ".to_owned());
        }
        super::edit::submit_new_group(s, tx);
    });
    assert_eq!(s.backend.calls(), ["app__favorite_local_snapshot"]);
}

#[test]
fn a_thing_vrchat_already_holds_cannot_be_copied_to_a_second_vrchat_group() {
    let mut s = state();
    s.route = Route::FavoriteWorlds;
    let items = page::visible(&s, Kind::World);
    let copy: Vec<String> =
        transfer::targets(&s, Kind::World, &items, true).into_iter().map(|g| g.label).collect();
    assert_eq!(copy, ["Later"]);
    let moves = transfer::targets(&s, Kind::World, &items, false);
    assert_eq!(moves.len(), 2);
    assert!(transfer::over_capacity(&moves[0], 1));
    let mode = vrcx_0_application::favorites::FavoriteTransferMode::Move;
    let batches = transfer::batches(&s, Kind::World, &items, &moves[0], mode);
    assert_eq!(batches.len(), 1);
    assert_eq!((batches[0].source.group.as_str(), batches[0].target.group.as_str()), ("worlds1", "worlds2"));
}

#[test]
fn ticking_and_removing_asks_first() {
    let s = run(state(), |s, tx| {
        crate::shell::go(s, Route::FavoriteWorlds, tx);
        select::select_all(s, Kind::World);
        select::ask_remove(s, Kind::World);
    });
    assert_eq!(s.features.favorites.pages[1].selected.len(), 2);
    assert!(s.ui.confirm.is_some());
    assert!(!s.backend.calls().contains(&"app__favorites_remove_selection"));
}

#[test]
fn the_export_has_the_chosen_fields_and_groups() {
    let s = state();
    let mut what = export::Export { kind: Kind::World, ..export::Export::default() };
    what.off.extend(["author", "thumbnail", "source"]);
    what.local = Some("7".into());
    let items = export::chosen(&s, &what);
    let csv = export::csv(&what, &items);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "ID,Name,Group");
    assert_eq!(lines[1], "wrld_b,Beta,Home");
    assert_eq!(lines.len(), 4);
}

#[test]
fn the_page_keeps_the_group_it_was_left_on() {
    let mut s = state();
    s.route = Route::FavoriteWorlds;
    let s = run(s, |s, tx| super::groups::select(s, Kind::World, Src::Local, "7", tx));
    assert_eq!(items::ids_of(&s, Kind::World, &model::local_groups(&s, Kind::World)[0]), ["wrld_c"]);
    let group = super::groups::selected(&s, Kind::World);
    assert!(group.is_some_and(|group| group.is(Src::Local, "7")));
    assert!(s.backend.calls().contains(&"favorites_set_preference"));
}

#[test]
fn an_import_ends_with_its_own_run() {
    let s = run(state(), |s, _| {
        s.features.favorites.import = Some(super::import::Import {
            run_id: Some("run".into()),
            ..super::import::Import::default()
        });
        super::import::status(s, &json!({ "runId": "other", "status": "completed" }));
        assert!(s.features.favorites.import.is_some());
        super::import::status(s, &json!({ "runId": "run", "status": "completed", "imported": 2 }));
    });
    assert!(s.features.favorites.import.is_none());
}

#[test]
fn every_page_and_dialog_draws() {
    for route in [
        Route::FavoriteFriends,
        Route::FavoriteWorlds,
        Route::FavoriteAvatars,
        Route::FavoriteGroups,
    ] {
        let s = run(state(), move |s, tx| crate::shell::go(s, route, tx));
        assert_eq!(s.visible_route(), route);
    }
    run(state(), |s, tx| {
        crate::shell::go(s, Route::FavoriteWorlds, tx);
        export::open(s, Kind::World, tx);
        super::share::open(s, Src::Remote, "world:worlds1", tx);
        super::edit(s, Kind::World, "wrld_a", "Alpha", tx);
        super::groups::start_naming(s, Kind::World, Src::Local, None);
    });
}

#[test]
fn the_page_fits_the_smallest_window() {
    let mut s = state();
    s.features.favorites.prefs.density[Kind::World as usize] = crate::favorites::Density::Standard;
    s.navigate(Route::FavoriteWorlds);
    let mut rt = Runtime::new(s, crate::view, (880.0, 560.0), Env::new(true, 1.0));
    rt.frame(0.016);
    for key in [
        "favorites-search",
        "favorites-view",
        "favorite-group-remote-world:worlds1",
        "favorite-remote:world:worlds1:wrld_b",
    ] {
        let found = rt.find(key);
        assert!(
            found.is_some_and(|(x, y)| x > 0.0 && x < 880.0 && y > 0.0 && y < 560.0),
            "{key} at {found:?}"
        );
    }
}

#[test]
fn a_person_in_several_groups_is_listed_and_counted_once() {
    let mut s = state();
    let (a, b) = ("usr_a", "usr_b");
    s.store.favorites = Favorites::from_snapshot(
        &json!({
            "favoriteFriendIds": [a, b],
            "favoriteFriendGroups": [{ "key": "friend:group_0", "displayName": "Close", "count": 2 }],
            "remoteFavoritesById": {
                "1": { "favoriteId": a, "type": "friend", "$groupKey": "friend:group_0" },
                "2": { "favoriteId": b, "type": "friend", "$groupKey": "friend:group_0" },
            },
        }),
        1,
    );
    for (id, tag) in [(a, "wrld_1:2"), (b, "")] {
        let presence = if tag.is_empty() {
            crate::store::Presence::Offline
        } else {
            crate::store::Presence::InGame(crate::store::Place::Instance(tag.into()))
        };
        let friend = crate::store::Friend {
            id: id.into(),
            name: format!("Friend {id}"),
            presence,
            ..crate::store::Friend::default()
        };
        s.store.roster.friends.insert(id.into(), friend);
    }
    let local = &mut s.features.favorites.local[Kind::Friend as usize];
    local.load = Load::Ready;
    local.groups = vec![LocalGroup { id: 1, name: "Games".into() }];
    local.members.insert("1".into(), vec![a.into(), b.into()]);
    s.route = Route::FavoriteFriends;
    let check = |s: &State| {
        let shown = page::visible(s, Kind::Friend);
        let ids: Vec<&str> = shown.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, [a, b]);
        let lines = super::list::lines(&shown, true, None, 1);
        assert_eq!(lines[0], super::list::Line::Heading(0, 1));
    };
    assert_eq!(super::groups::all_group(&s, Kind::Friend).count, 2);
    check(&s);
    s.features.favorites.pages[0].search = rune::TextEdit::new("friend".to_owned());
    check(&s);
}

#[test]
fn moving_puts_the_entry_where_it_was_dropped() {
    let mut list = vec![1, 2, 3, 4];
    assert!(super::order::moved(&mut list, 0, 2));
    assert_eq!(list, [2, 3, 1, 4]);
    assert!(super::order::moved(&mut list, 3, 0));
    assert_eq!(list, [4, 2, 3, 1]);
    for (from, to) in [(1, 1), (4, 0), (0, 4)] {
        assert!(!super::order::moved(&mut list, from, to));
    }
    let ids: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
    let chosen = ["b".to_owned(), "d".to_owned()];
    assert_eq!(super::order::to_end(ids.clone(), &chosen, true), ["b", "d", "a", "c"]);
    assert_eq!(super::order::to_end(ids, &chosen, false), ["a", "c", "b", "d"]);
}
