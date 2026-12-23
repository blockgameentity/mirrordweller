use super::*;

fn person(id: &str, kind: Kind, location: &str) -> Facts {
    Facts {
        id: id.to_owned(),
        lower: id.to_owned(),
        status: "active".to_owned(),
        kind,
        location: location.to_owned(),
        ..Facts::default()
    }
}

struct Case {
    people: Vec<Facts>,
    prefs: Prefs,
    open: OpenSections,
    favorites: Vec<FavoriteSet>,
}

impl Case {
    fn rows(&self, query: &str) -> Vec<Row> {
        build(&Input {
            people: &self.people,
            me: None,
            prefs: &self.prefs,
            open: &self.open,
            favorites: &self.favorites,
            my_location: "",
            in_my_room: &HashSet::new(),
            query,
            only: None,
        })
    }
}

fn case() -> Case {
    let room = "wrld_a:1~region(eu)";
    Case {
        people: vec![
            person("ann", Kind::Online, room),
            person("bo", Kind::Online, room),
            person("cy", Kind::Online, "private"),
            person("di", Kind::Website, ""),
            person("ed", Kind::Offline, ""),
        ],
        prefs: Prefs::default(),
        open: OpenSections { active: true, ..OpenSections::default() },
        favorites: vec![FavoriteSet {
            key: "group_0".into(),
            label: "Best".into(),
            ids: vec!["cy".into()],
        }],
    }
}

fn ids(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            Row::Friend { id, section, .. } => Some(format!("{section}:{id}")),
            _ => None,
        })
        .collect()
}

#[test]
fn friends_sharing_an_instance_are_grouped_and_not_listed_twice() {
    let rows = case().rows("");
    assert_eq!(
        ids(&rows),
        [
            "favorites:cy",
            "wrld_a:1~region(eu):ann",
            "wrld_a:1~region(eu):bo",
            "active:di",
            "offline:ed",
        ]
    );
}

#[test]
fn a_collapsed_section_keeps_its_count_and_hides_its_people() {
    let mut case = case();
    case.open.offline = false;
    let rows = case.rows("");
    assert!(rows.contains(&Row::Section { key: "offline", count: Some(1), open: false }));
    assert!(!ids(&rows).contains(&"offline:ed".to_owned()));
}

#[test]
fn the_status_sort_puts_join_me_first_and_offline_last() {
    let mut a = person("a", Kind::Online, "private");
    a.status = "busy".into();
    let mut b = person("b", Kind::Online, "private");
    b.status = "join me".into();
    let c = person("c", Kind::Offline, "");
    let mut people = vec![&c, &a, &b];
    sort(&mut people, &[Some(Sort::Status), None, None]);
    assert_eq!(people.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["b", "a", "c"]);
}

#[test]
fn a_filter_that_matches_nobody_says_so() {
    assert_eq!(case().rows("zzz"), [Row::Message("side_panel.filter_no_results")]);
}

#[test]
fn a_thousand_friends_are_arranged_quickly() {
    let mut case = case();
    case.people = (0..1000)
        .map(|i| person(&format!("friend{i}"), Kind::Online, &format!("wrld_a:{}~region(eu)", i % 200)))
        .collect();
    let started = std::time::Instant::now();
    assert!(case.rows("").len() > 1000);
    assert!(started.elapsed() < std::time::Duration::from_millis(100));
}
