//! Tests for the entity dialog models, kept out of the module file so both
//! stay inside the size cap.

use super::*;

    #[test]
    fn the_user_strip_follows_whether_it_is_your_own_profile() {
        let own = user_tabs(true, false);
        assert_eq!(own.first().map(|tab| tab.value), Some("info"));
        assert!(own.iter().any(|tab| tab.value == "instance-history"));
        assert!(!own.iter().any(|tab| tab.value == "mutual"));
        assert!(!own.iter().any(|tab| tab.value == "activity"));
        // A visitor gets the two "only when it is someone else" tabs by name,
        // and the feed tab is carried hidden.
        let other = user_tabs(false, false);
        assert!(other.iter().any(|tab| tab.value == "mutual"));
        assert!(other.iter().any(|tab| tab.value == "activity"));
        assert!(!other.iter().any(|tab| tab.value == "instance-history"));
        assert!(other.iter().any(|tab| tab.value == "feed" && tab.hidden));
        // Opting out of shared connections removes the mutual tab.
        let opted_out = user_tabs(false, true);
        assert!(!opted_out.iter().any(|tab| tab.value == "mutual"));
        assert!(opted_out.iter().any(|tab| tab.value == "groups"));
        assert_eq!(other.last().map(|tab| tab.value), Some("json"));
    }

    #[test]
    fn the_world_group_and_avatar_strips_hide_their_optional_tabs() {
        let plain = world_tabs(false, false);
        assert_eq!(
            plain.iter().map(|tab| tab.value).collect::<Vec<_>>(),
            vec!["instances", "visit-history", "info", "json"]
        );
        let full = world_tabs(true, true);
        assert!(full.iter().any(|tab| tab.value == "screenshots"));
        assert!(full.iter().any(|tab| tab.value == "store"));

        let group = group_tabs(false, false);
        assert!(!group.iter().any(|tab| tab.value == "instances"));
        assert!(group.iter().any(|tab| tab.value == "instance-history"));
        assert!(group_tabs(true, true).iter().any(|tab| tab.value == "store"));

        assert_eq!(avatar_tabs(false).len(), 2);
        assert!(avatar_tabs(true).iter().any(|tab| tab.value == "performance"));
    }

    #[test]
    fn a_preferred_tab_falls_back_when_it_is_not_offered() {
        let tabs = user_tabs(true, false);
        assert_eq!(resolve_tab_value(&tabs, "avatars", "info"), "avatars");
        assert_eq!(resolve_tab_value(&tabs, "mutual", "info"), "info");
        assert_eq!(resolve_tab_value(&[], "anything", "info"), "info");
    }

    #[test]
    fn kinds_round_trip_and_refuse_anything_else() {
        for kind in [Kind::User, Kind::World, Kind::Group, Kind::Avatar] {
            assert_eq!(Kind::parse(kind.key()), Some(kind));
        }
        assert_eq!(Kind::parse(""), None);
        assert_eq!(Kind::parse("User"), None);
        assert_eq!(Kind::default(), Kind::User);
        assert_eq!(Kind::Group.prefix(), "dialog.group");
    }

    #[test]
    fn the_store_opens_navigates_and_closes() {
        let mut host = Host::default();
        assert!(!host.is_open());
        host.open(Kind::World, "wrld_1", "Alpha");
        assert!(host.is_open());
        assert_eq!(host.breadcrumbs.len(), 1);
        let active = host.active.as_ref().expect("open");
        assert_eq!(active.tab, "instances");
        // A tab the strip does not offer, and the hidden feed tab, are refused.
        host.select_tab("mutual");
        assert_eq!(host.active.as_ref().map(|a| a.tab.as_str()), Some("instances"));
        host.select_tab("info");
        assert_eq!(host.active.as_ref().map(|a| a.tab.as_str()), Some("info"));
        host.close();
        assert!(!host.is_open());
        assert!(host.breadcrumbs.is_empty());
    }

    #[test]
    fn a_hidden_tab_is_never_selected() {
        let mut host = Host::default();
        host.open(Kind::User, "usr_1", "Ada");
        host.active.as_mut().expect("open").own = false;
        host.select_tab("feed");
        assert_eq!(host.active.as_ref().map(|a| a.tab.as_str()), Some("info"));
        host.select_tab("mutual");
        assert_eq!(host.active.as_ref().map(|a| a.tab.as_str()), Some("mutual"));
    }

    #[test]
    fn tab_counts_cap_the_instance_history_label() {
        let mut host = Host::default();
        host.open(Kind::User, "usr_1", "Ada");
        let active = host.active.as_mut().expect("open");
        active.counts = vec![("mutual", 3), ("instance-history", 1500), ("groups", 0)];
        assert_eq!(active.count_text("mutual"), Some("3".to_owned()));
        assert_eq!(active.count_text("instance-history"), Some("999+".to_owned()));
        assert_eq!(active.count_text("groups"), None);
        assert_eq!(active.count_text("today"), None);
    }

    #[test]
    fn popping_the_trail_cuts_it_back() {
        let mut host = Host::default();
        host.open(Kind::User, "usr_1", "Ada");
        host.open(Kind::Group, "grp_1", "Club");
        host.open(Kind::World, "wrld_1", "Alpha");
        assert_eq!(host.breadcrumbs.len(), 3);
        host.pop_to(1);
        assert_eq!(host.breadcrumbs.len(), 2);
        assert_eq!(host.active.as_ref().map(|a| a.entity_id.clone()), Some("grp_1".to_owned()));
        // An index past the trail changes nothing.
        host.pop_to(9);
        assert_eq!(host.active.as_ref().map(|a| a.entity_id.clone()), Some("grp_1".to_owned()));
    }
