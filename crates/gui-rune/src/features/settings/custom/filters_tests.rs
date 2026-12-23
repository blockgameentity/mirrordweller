use super::*;


fn selected(keys: &[&str]) -> ActivityRule {
    ActivityRule {
        scope: ActivityScope::SelectedFavorites,
        favorite_group_keys: ActivityFavoriteGroupKeys::Selected(
            keys.iter().map(|k| (*k).to_owned()).collect(),
        ),
    }
}

#[test]
fn removing_the_last_group_means_all_or_off() {
    let friend = toggled("friend.online", selected(&["a"]), "a");
    assert_eq!(friend.favorite_group_keys, ActivityFavoriteGroupKeys::All);
    assert_eq!(friend.scope, ActivityScope::SelectedFavorites);
    let group = toggled(GROUP_INSTANCE, selected(&["group:1"]), "group:1");
    assert_eq!(group.scope, ActivityScope::Off);
}
