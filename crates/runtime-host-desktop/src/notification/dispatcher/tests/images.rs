//! Which picture a notification shows.

use super::super::{friend_actor_image, notification_image_urls};
use super::*;
use vrcx_0_contracts::activity::ActivityKind;

#[test]
fn desktop_shows_only_friend_icons_while_external_overlays_fall_back_to_the_notification_image() {
    let plan = NotificationDeliveryPlan {
        desktop: true,
        xs: true,
        ..NotificationDeliveryPlan::default()
    };
    let preferences = NotificationDeliveryPreferences::default();
    let friend = "https://api.example.test/api/1/image/file_0123abcd/4/128".to_string();
    let thumbnail = "https://assets.example.test/video.png";

    assert_eq!(
        notification_image_urls(plan, &preferences, Some(friend.clone()), thumbnail),
        (Some(friend.clone()), Some(friend.clone()))
    );
    assert_eq!(
        notification_image_urls(plan, &preferences, None, thumbnail),
        (None, Some(thumbnail.to_string()))
    );
    assert_eq!(
        notification_image_urls(plan, &preferences, None, " "),
        (None, None)
    );
    let switched_off = NotificationDeliveryPreferences {
        desktop_notification_avatars: false,
        image_notifications: false,
        ..NotificationDeliveryPreferences::default()
    };
    assert_eq!(
        notification_image_urls(plan, &switched_off, Some(friend), thumbnail),
        (None, None)
    );
}

#[test]
fn local_notifications_only_show_cached_friend_icons() {
    let resolver = vrcx_0_application_activity::notification::NotificationResolver::new(
        std::sync::Arc::new(UserIconRemote),
    );
    let friends: std::sync::Arc<
        dyn vrcx_0_application_activity::notification::CachedNotificationUserImageResolver,
    > = std::sync::Arc::new(FriendIcons);
    resolver.attach_realtime(&friends);

    assert_eq!(
        friend_actor_image(&resolver, &image_job("usr_friend")).as_deref(),
        Some("https://api.example.test/api/1/image/file_0123abcd/4/128")
    );
    assert_eq!(
        friend_actor_image(&resolver, &image_job("usr_traveler")),
        None
    );
    assert_eq!(friend_actor_image(&resolver, &image_job("usr_self")), None);
}

#[test]
fn a_boop_shows_what_it_came_with_before_the_face_of_its_sender() {
    let resolver = vrcx_0_application_activity::notification::NotificationResolver::new(
        std::sync::Arc::new(UserIconRemote),
    );
    let friends: std::sync::Arc<
        dyn vrcx_0_application_activity::notification::CachedNotificationUserImageResolver,
    > = std::sync::Arc::new(FriendIcons);
    resolver.attach_realtime(&friends);
    let mut boop = image_job("usr_friend");
    boop.delivery.entry.kind = ActivityKind::Boop;
    assert!(friend_actor_image(&resolver, &boop).is_some_and(|url| url.contains("file_0123abcd")));

    let emoji = "https://wiki-files.vrchat.com/Crying.webp";
    boop.delivery.entry.content.image_url = emoji.into();
    assert_eq!(friend_actor_image(&resolver, &boop).as_deref(), Some(emoji));
}
