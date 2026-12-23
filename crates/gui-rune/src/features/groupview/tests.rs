use serde_json::{Value, json};

use super::roles_model::{self, Form, Viewer};
use super::{Tab, events, gallery, instances, instances_model, load, members, roles, store_tab, strip, visits};
use crate::entitydialog::Kind;
use crate::state::State;

const GROUP: &str = "grp_1";

fn run(state: State, f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let size = (880.0, 560.0);
    let mut rt = rune::Runtime::new(state, crate::view, size, rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

fn inspected() -> State {
    run(State::default(), |s, tx| crate::shell::inspect(s, Kind::Group, GROUP, "Crew", tx))
}

fn group() -> Value {
    json!({
        "id": GROUP,
        "name": "Crew",
        "description": "We meet on Fridays.",
        "shortCode": "CREW",
        "discriminator": "1234",
        "privacy": "default",
        "joinState": "open",
        "memberCount": 2,
        "ownerId": "usr_owner",
        "storeId": "sto_1",
        "galleries": [{ "id": "ggal_1", "name": "Photos", "membersOnly": false }],
        "roles": [
            { "id": "grol_mod", "name": "Mods", "order": 1, "isManagementRole": true, "permissions": ["group-members-manage"] },
            { "id": "grol_all", "name": "Member", "order": 9, "defaultRole": true, "permissions": [] },
        ],
        "myMember": {
            "membershipStatus": "member",
            "roleIds": ["grol_mod"],
            "permissions": ["group-galleries-manage", "group-calendar-manage"],
        },
    })
}

fn loaded() -> State {
    let mut s = run(inspected(), |s, tx| load::arrived(s, group(), tx));
    s.signed_in = true;
    s
}

#[test]
fn opening_a_group_asks_for_its_profile() {
    let s = inspected();
    assert_eq!(s.features.groupview.id, GROUP);
    assert!(!s.backend.calls().is_empty());
}

#[test]
fn every_tab_draws_and_asks_for_its_rows() {
    let s = loaded();
    for (tab, call) in [
        (Tab::Info, None),
        (Tab::Posts, None),
        (Tab::Events, None),
        (Tab::Members, Some("group_members")),
        (Tab::Gallery, Some("group_gallery")),
        (Tab::Store, Some("app__vrchat_economy_store_get")),
        (Tab::Instances, Some("app__runtime_group_instances_refresh")),
        (Tab::Json, None),
    ] {
        // A tab already asked for is not asked for again.
        let mut fresh = s.clone();
        fresh.features.groupview.members = members::Members::default();
        fresh.features.groupview.gallery = gallery::Gallery::default();
        fresh.features.groupview.store = store_tab::Store::default();
        let before = fresh.backend.calls().len();
        let drawn = run(fresh, move |s, tx| load::show(s, tab, tx));
        assert_eq!(drawn.features.groupview.tab, tab);
        if let Some(call) = call {
            assert!(drawn.backend.calls()[before..].contains(&call), "{tab:?} did not ask {call}");
        }
    }
}

#[test]
fn members_go_under_their_highest_role_and_the_rest_under_everyone() {
    let mut s = loaded();
    s.features.groupview.members.rows = vec![
        json!({ "userId": "usr_a", "roleIds": ["grol_mod"], "user": { "displayName": "Ann" } }),
        json!({ "userId": "usr_b", "roleIds": [], "user": { "displayName": "Bo" } }),
    ];
    let rows = s.features.groupview.members.rows.clone();
    let rows: Vec<&Value> = rows.iter().collect();
    let buckets = super::members_view::buckets(&s, &rows, 2);
    let summary: Vec<(&str, usize, bool)> =
        buckets.iter().map(|it| (it.key.as_str(), it.count, it.open)).collect();
    assert_eq!(summary, [("grol_mod", 1, true), ("members", 1, true)]);
    // A crowd is open as well, until it is folded.
    assert!(super::members_view::buckets(&s, &rows, 500)[1].open);
    s.features.groupview.members.toggled.insert("false:members".to_owned());
    assert!(!super::members_view::buckets(&s, &rows, 500)[1].open);
}

#[test]
fn a_member_search_lists_server_matches_then_loaded_names() {
    let mut data = members::Members {
        rows: vec![
            json!({ "userId": "usr_a", "user": { "displayName": "Annie" } }),
            json!({ "userId": "usr_b", "user": { "displayName": "Bo" } }),
        ],
        found: vec![json!({ "userId": "usr_c", "user": { "displayName": "Anton" } })],
        search_load: crate::store::Load::Ready,
        ..members::Members::default()
    };
    data.search = rune::TextEdit::new("an".to_owned());
    let found: Vec<&str> = members::matches(&data).iter().map(|row| members::user_id(row)).collect();
    assert_eq!(found, ["usr_c", "usr_a"]);
}

#[test]
fn gallery_rights_follow_ownership_permissions_and_gallery_roles() {
    let gallery = json!({ "roleIdsToSubmit": ["grol_mod"] });
    let group = json!({ "ownerId": "usr_owner", "myMember": { "roleIds": ["grol_mod"] } });
    let mine = gallery::rights(&group, Some(&gallery), "usr_me");
    assert_eq!((mine.manage_all, mine.manage, mine.submit), (false, false, true));
    assert!(gallery::removable(mine, &json!({ "submittedByUserId": "usr_me" }), "usr_me"));
    assert!(!gallery::removable(mine, &json!({ "submittedByUserId": "usr_x" }), "usr_me"));
    assert!(gallery::rights(&group, Some(&gallery), "usr_owner").manage_all);
}

fn role(id: &str, order: i64, extra: Value) -> Value {
    let mut role = json!({ "id": id, "name": id, "order": order, "permissions": [] });
    if let (Some(role), Some(extra)) = (role.as_object_mut(), extra.as_object()) {
        role.extend(extra.clone());
    }
    role
}

#[test]
fn only_roles_below_your_own_can_be_changed_or_moved() {
    let rows = vec![
        role("owner", 0, json!({ "permissions": ["*"] })),
        role("mine", 1, json!({})),
        role("low", 2, json!({})),
        role("lower", 3, json!({})),
    ];
    let viewer = Viewer { manage: true, my_roles: vec!["mine".into()], member: true, ..Viewer::default() };
    assert!(roles_model::editability(Some(&rows[1]), &rows, &viewer).read_only);
    assert!(!roles_model::editability(Some(&rows[2]), &rows, &viewer).read_only);
    let section: Vec<String> = ["owner", "mine", "low", "lower"].map(str::to_owned).to_vec();
    assert_eq!(roles_model::reorder(&rows, &section, "low", true, &viewer), None);
    assert_eq!(
        roles_model::reorder(&rows, &section, "lower", true, &viewer),
        Some(vec![("lower".to_owned(), 2), ("low".to_owned(), 3)])
    );
}

#[test]
fn a_role_change_sends_only_what_may_change() {
    let default = role("all", 9, json!({ "defaultRole": true, "permissions": ["group-invites-create"] }));
    let viewer = Viewer { manage_default: true, ..Viewer::default() };
    let may = roles_model::editability(Some(&default), std::slice::from_ref(&default), &viewer);
    let params = roles_model::mutation(&Form::of(Some(&default)), may);
    assert_eq!(params, json!({ "permissions": ["group-invites-create"] }));
}

#[test]
fn a_new_role_needs_a_name_before_it_is_created() {
    let mut s = loaded();
    s.features.groupview.roles.selected = roles::NEW.to_owned();
    s.features.groupview.profile["myMember"]["permissions"] = json!(["*"]);
    let s = run(s, |s, _| roles::save(s));
    assert!(!s.features.groupview.roles.saving);
}

#[test]
fn open_instances_are_the_groups_own_with_yours_first() {
    let rows = vec![
        json!({ "location": "wrld_a:1~group(grp_1)", "userCount": 9, "world": { "name": "A", "capacity": 9 } }),
        json!({ "location": "wrld_b:2~group(grp_1)", "userCount": 1 }),
        json!({ "location": "wrld_c:3~group(grp_2)", "userCount": 50 }),
        json!({ "location": "wrld_d:4~group(grp_1)", "closedAt": "2026-01-01T00:00:00Z" }),
    ];
    let rooms = instances_model::rooms(&rows, GROUP, "wrld_b:2~group(grp_1)");
    let worlds: Vec<&str> = rooms.iter().map(|room| room.world_id.as_str()).collect();
    assert_eq!(worlds, ["wrld_b", "wrld_a"]);
    assert!(rooms[1].full());
}

#[test]
fn instances_pushed_for_another_account_are_ignored() {
    let payload = json!({ "status": "ready", "userId": "usr_other", "instances": [{ "location": "wrld_a:1" }] });
    let s = run(State::default(), move |s, _| instances::apply(s, &payload));
    assert!(s.features.groupview.instances.rows.is_empty());
}

#[test]
fn a_pushed_instance_keeps_only_what_a_room_shows_of_its_world() {
    let world = json!({ "id": "wrld_a", "name": "A", "capacity": 9, "description": "long", "unityPackages": [1] });
    let mut row = json!({ "location": "wrld_a:1", "world": world, "instance": { "world": world, "userCount": 2 } });
    instances::slim(&mut row);
    let kept = json!({ "id": "wrld_a", "name": "A", "capacity": 9 });
    assert_eq!(row, json!({ "location": "wrld_a:1", "world": kept, "instance": { "world": kept, "userCount": 2 } }));
}

#[test]
fn prices_and_ownership_read_like_the_store() {
    assert_eq!(store_tab::price(&json!({ "priceTokens": 1200 })), "1,200V");
    let bought = [
        json!({ "purchaseActive": true, "buyerId": "usr_me", "listingId": "prlis_1", "products": [{ "id": "prd_1" }] }),
        json!({ "purchaseActive": false, "buyerId": "usr_me", "listingId": "prlis_2" }),
        json!({ "purchaseActive": true, "buyerId": "usr_x", "listingId": "prlis_3" }),
    ];
    assert_eq!(store_tab::owned(&bought, "usr_me"), (vec!["prlis_1".to_owned()], vec!["prd_1".to_owned()]));
}

#[test]
fn a_saved_event_file_is_read_from_text_or_base64() {
    assert_eq!(
        events::calendar_text(200, "BEGIN:VCALENDAR").as_deref().ok(),
        Some("BEGIN:VCALENDAR")
    );
    assert!(events::calendar_text(404, "").is_err());
}

fn drawn(state: State, key: &str) -> bool {
    let mut rt = rune::Runtime::new(state, crate::view, (880.0, 560.0), rune::Env::new(true, 1.0));
    rt.frame(0.0);
    rt.find(key).is_some()
}

fn filled() -> State {
    let mut s = loaded();
    let gv = &mut s.features.groupview;
    gv.members.load = crate::store::Load::Ready;
    gv.members.rows = vec![json!({ "userId": "usr_a", "roleIds": ["grol_mod"], "user": { "displayName": "Ann" } })];
    gv.posts.load = crate::store::Load::Ready;
    gv.posts.rows = vec![json!({ "id": "not_1", "title": "Hi", "text": "News", "authorId": "usr_a" })];
    gv.events.load = crate::store::Load::Ready;
    gv.events.rows = vec![json!({
        "id": "cal_1", "title": "Meet", "startsAt": "2030-01-01T10:00:00Z", "endsAt": "2030-01-01T11:00:00Z",
    })];
    gv.instances.rows = vec![json!({ "location": "wrld_a:1~group(grp_1)", "userCount": 3 })];
    s
}

#[test]
fn the_tabs_put_their_rows_on_screen() {
    for (tab, key) in [
        (Tab::Info, "group-view"),
        (Tab::Members, "member-usr_a"),
        (Tab::Events, "event-cal_1"),
        (Tab::Instances, "room-0"),
        (Tab::Gallery, "gallery-ggal_1"),
        (Tab::Store, "store-refresh"),
        (Tab::Json, "group-json-copy"),
        (Tab::Posts, "group-view"),
    ] {
        let mut s = filled();
        s.features.groupview.tab = tab;
        assert!(drawn(s, key), "{tab:?} did not draw {key}");
    }
}

#[test]
fn every_dialog_draws_over_the_group() {
    use super::editor::Open;
    let location = || "wrld_a:1~group(grp_1)".to_owned();
    for (dialog, key) in [
        (Open::Invite, "group-invite-form"),
        (Open::Collection, "group-collection-form"),
        (Open::Post, "dialog-cancel"),
        (Open::Event, "dialog-cancel"),
        (Open::Profile, "dialog-cancel"),
        (Open::Media, "group-media-form"),
        (Open::Roles, "roles-dialog"),
        (Open::Gallery, "gallery-form"),
        (Open::GalleryImage, "gallery-image-form"),
        (Open::Rename { location: location() }, "instance-rename"),
        (Open::CalendarLink { location: location() }, "instance-link"),
    ] {
        let mut s = filled();
        s.features.groupview.dialog = Some(dialog.clone());
        assert!(drawn(s, key), "{dialog:?} did not draw {key}");
    }
}

#[test]
fn a_visit_is_marked_for_three_hours_but_not_while_there() {
    let at = |time: &str| chrono::DateTime::parse_from_rfc3339(time).unwrap().with_timezone(&chrono::Utc);
    let visits = visits::read(&[
        json!({ "location": "wrld_a:1~group(grp_1)", "created_at": "2026-05-01T10:00:00Z", "time": 120_000 }),
        json!({ "location": "wrld_a:1~group(grp_1)", "created_at": "2026-05-01T12:00:00Z", "time": 60_000 }),
    ]);
    assert_eq!(visits[0].at, "2026-05-01T12:00:00Z");
    let room = "wrld_a:1~group(grp_1)~region(eu)";
    assert!(visits::badge(&visits, room, "", at("2026-05-01T12:40:00Z")).is_some());
    assert!(visits::badge(&visits, room, "", at("2026-05-01T16:00:00Z")).is_none());
    assert!(visits::badge(&visits, room, room, at("2026-05-01T12:40:00Z")).is_none());
    assert!(visits::badge(&visits, "wrld_a:2", "", at("2026-05-01T12:40:00Z")).is_none());
}

#[test]
fn tabs_that_do_not_fit_make_way_for_more() {
    let widths = [60.0; 4];
    assert_eq!(strip::fitting(&widths, 50.0, 400.0), 4);
    let shown = strip::fitting(&widths, 50.0, 200.0);
    assert!(shown < 4);
    assert!(shown as f32 * 60.0 + 50.0 <= 200.0);
}

#[test]
fn an_instance_lists_the_people_it_names() {
    let rows = vec![json!({
        "location": "wrld_a:1~group(grp_1)",
        "users": [{ "id": "usr_1", "displayName": "Marlowe" }],
    })];
    let rooms = instances_model::rooms(&rows, GROUP, "");
    assert_eq!(rooms[0].people, [("usr_1".to_owned(), "Marlowe".to_owned())]);
}

#[test]
fn an_unnamed_author_is_looked_up_once() {
    let mut s = loaded();
    s.features.groupview.profile["announcement"] = json!({ "id": "not_1", "authorId": "usr_stranger" });
    super::posts::name_people(&mut s);
    super::posts::name_people(&mut s);
    let asked = s.backend.calls().iter().filter(|call| **call == "group_post_author_get").count();
    assert_eq!(asked, 1);
}
