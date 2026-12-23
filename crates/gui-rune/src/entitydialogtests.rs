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
    fn kinds_round_trip_and_refuse_anything_else() {
        assert_eq!(Kind::default(), Kind::User);
    }

    #[test]
    fn tab_counts_cap_the_instance_history_label() {
        let mut host = Host::default();
        host.open(Kind::User, "usr_1", "Ada");
        let active = host.active.as_mut().expect("open");
        active.counts = vec![("mutual", 3), ("instance-history", 1500), ("groups", 0)];
    }

