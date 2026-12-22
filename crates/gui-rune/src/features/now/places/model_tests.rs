use super::*;

fn person(id: &str, location: &str) -> Person {
    let spot = match location {
        "private" => Spot::Private,
        "" => Spot::Nowhere,
        other => Spot::At(other.to_owned()),
    };
    Person { id: id.to_owned(), name: id.to_owned(), spot, ..Person::default() }
}

fn options() -> Options {
    Options {
        sorts: vec!["Sort Alphabetically".to_owned()],
        same_instance_in_online: true,
        favorites_in_online: true,
        ..Options::default()
    }
}

fn ids<'a>(section: &'a Section) -> Vec<&'a str> {
    section.people.iter().map(|person| person.id.as_str()).collect()
}

#[test]
fn online_lists_shared_places_then_favourites_others_private_and_the_website() {
    let mut web = person("web", "");
    web.bucket = Bucket::Active;
    let people = vec![
        person("b", "wrld_x:1"),
        person("a", "wrld_x:1"),
        person("fav", "wrld_y:2"),
        person("solo", "wrld_z:3"),
        person("hidden", "private"),
        web,
    ];
    let favorites = Favorites { all: ["fav".to_owned()].into(), ..Favorites::default() };
    let options = options();
    let lists = Lists::new(&people, &favorites, &options, "");
    let sections = lists.sections(Segment::Online, "", &favorites, &options);
    let titles: Vec<_> = sections.iter().map(|section| section.title.clone()).collect();
    assert_eq!(
        titles,
        [Title::Together, Title::FavoriteFriends, Title::Others, Title::Private, Title::Website]
    );
    assert_eq!(ids(&sections[0]), ["a", "b"]);
    assert_eq!(ids(&sections[2]), ["solo"]);
    assert_eq!(lists.count(Segment::Online, &options), 5);
}

#[test]
fn hiding_favourites_keeps_the_ones_sharing_an_instance() {
    let people =
        vec![person("fav", "wrld_x:1"), person("other", "wrld_x:1"), person("lone", "wrld_y:1")];
    let favorites =
        Favorites { all: ["fav".to_owned(), "lone".to_owned()].into(), ..Favorites::default() };
    let options = Options { favorites_in_online: false, ..options() };
    let lists = Lists::new(&people, &favorites, &options, "");
    let sections = lists.sections(Segment::Online, "", &favorites, &options);
    assert_eq!(sections.len(), 1);
    assert_eq!(ids(&sections[0]), ["fav", "other"]);
}

#[test]
fn my_instance_is_shared_with_a_single_friend() {
    let mut observed = person("seen", "private");
    observed.with_me = true;
    let people = vec![observed, person("alone", "wrld_y:1")];
    let candidates: Vec<&Person> = people.iter().collect();
    let groups = shared(&candidates, "wrld_x:1");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].0, "wrld_x:1");
}

#[test]
fn a_search_looks_through_every_list_and_place() {
    let mut off = person("zed", "");
    off.bucket = Bucket::Offline;
    off.status_text = "Cat cafe".to_owned();
    let mut there = person("amy", "wrld_x:1");
    there.place_words = "the cat garden".to_owned();
    let people = vec![off, there, person("bob", "private")];
    let favorites = Favorites::default();
    let lists = Lists::new(&people, &favorites, &options(), "");
    let sections = lists.sections(Segment::Offline, " CAT ", &favorites, &options());
    assert_eq!(ids(&sections[0]), ["amy", "zed"]);
}

#[test]
fn favourites_divide_into_groups_in_the_chosen_order() {
    let people = vec![person("a", "private"), person("b", "private")];
    let favorites = Favorites {
        groups: vec![
            ("g1".to_owned(), "Alpha".to_owned(), vec!["a".to_owned()]),
            ("g2".to_owned(), "Beta".to_owned(), vec!["b".to_owned()]),
        ],
        all: ["a".to_owned(), "b".to_owned()].into(),
    };
    let options = Options {
        divide_by_group: true,
        group_order: vec!["g2".to_owned()],
        ..options()
    };
    let lists = Lists::new(&people, &favorites, &options, "");
    let sections = lists.sections(Segment::Favorite, "", &favorites, &options);
    let titles: Vec<_> = sections.iter().map(|section| section.title.clone()).collect();
    assert_eq!(titles, [Title::Group("Beta".into()), Title::Group("Alpha".into())]);
}

#[test]
fn sort_order_follows_status_then_the_later_method() {
    let mut busy = person("a", "private");
    busy.status = "busy".to_owned();
    let mut join = person("z", "private");
    join.status = "join me".to_owned();
    let mut list = vec![&busy, &join];
    sort(&mut list, &["Sort by Status".to_owned(), "Sort Alphabetically".to_owned()]);
    assert_eq!(list[0].id, "z");
}

#[test]
fn the_newest_arrival_sorts_first_by_time_in_instance() {
    let mut old = person("old", "wrld_x:1");
    old.since_ms = Some(10);
    let mut new = person("new", "wrld_x:1");
    new.since_ms = Some(20);
    let mut list = vec![&old, &new];
    sort(&mut list, &["Sort by Time in Instance".to_owned()]);
    assert_eq!(list[0].id, "new");
}

#[test]
fn worlds_put_mine_first_then_the_busiest() {
    let people = vec![
        person("a", "wrld_b:1"),
        person("b", "wrld_b:2"),
        person("c", "wrld_a:1"),
    ];
    let list: Vec<&Person> = people.iter().collect();
    let groups = worlds(&list, "wrld_a:1", str::to_owned);
    assert_eq!(groups[0].world_id, "wrld_a");
    assert_eq!(groups[1].instances.len(), 2);
}
