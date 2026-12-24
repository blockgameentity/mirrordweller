use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::{FeedKind, FeedRecord, FeedRepo};

use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

pub fn seed_feed_avatar_row(
    db: &DatabaseService,
    owner_user_id: &str,
    (created_at, user_id, display_name, owner_id, avatar_name): (&str, &str, &str, &str, &str),
) -> Result<(), Error> {
    let owner = crate::common::normalize_text(owner_user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        FeedRepo::new(store).append(
            &owner,
            FeedRecord {
                kind: Some(FeedKind::Avatar),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                user_id: user_id.into(),
                display_name: display_name.into(),
                owner_id: owner_id.into(),
                avatar_name: avatar_name.into(),
                ..FeedRecord::default()
            },
        )?;
        Ok(())
    })
}

pub fn seed_feed_bio_row(
    db: &DatabaseService,
    owner_user_id: &str,
    (created_at, user_id, display_name, bio, previous_bio): (&str, &str, &str, &str, &str),
) -> Result<(), Error> {
    let owner = crate::common::normalize_text(owner_user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        FeedRepo::new(store).append(
            &owner,
            FeedRecord {
                kind: Some(FeedKind::Bio),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                user_id: user_id.into(),
                display_name: display_name.into(),
                bio: bio.into(),
                previous_bio: previous_bio.into(),
                ..FeedRecord::default()
            },
        )?;
        Ok(())
    })
}

pub fn seed_feed_online_row(
    db: &DatabaseService,
    owner_user_id: &str,
    (created_at, user_id, display_name): (&str, &str, &str),
) -> Result<(), Error> {
    let owner = crate::common::normalize_text(owner_user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        FeedRepo::new(store).append(
            &owner,
            FeedRecord {
                kind: Some(FeedKind::OnlineOffline),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                user_id: user_id.into(),
                display_name: display_name.into(),
                event_type: "Online".into(),
                ..FeedRecord::default()
            },
        )?;
        Ok(())
    })
}

pub fn seed_feed_gps_rows(db: &DatabaseService, user_id: &str, rows: i64) -> Result<(), Error> {
    let user_prefix = crate::common::normalize_text(user_id);
    normalize_user_table_prefix(&user_prefix)?;
    db.with_store(|store| {
        let repo = FeedRepo::new(store);
        let mut records = Vec::with_capacity(rows.max(0) as usize);
        for n in 1..=rows {
            let secs = 1_700_000_000_i64 + n * 60;
            let dt = chrono::DateTime::from_timestamp(secs, 0)
                .unwrap()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            records.push(FeedRecord {
                kind: Some(FeedKind::Gps),
                created_at: dt,
                created_at_ms: (secs * 1000) as u64,
                user_id: format!("usr_{:08x}-0000-0000-0000-000000000000", (n * 7919) % 500),
                display_name: format!("Friend {}", (n * 7919) % 500),
                location: format!(
                    "wrld_{:08x}-1111-2222-3333-444444444444:{}~region(jp)",
                    (n * 104729) % 20000,
                    n % 99999
                ),
                world_name: format!("World {}", (n * 104729) % 20000),
                previous_location: format!(
                    "wrld_{:08x}-1111-2222-3333-444444444444:{}~private(usr_{:08x})~region(us)",
                    (n * 104729 + 1) % 20000,
                    n % 99999,
                    n % 500
                ),
                time_ms: (n * 37) % 100_000,
                group_name: if n % 10 == 0 {
                    format!("Group {}", n % 300)
                } else {
                    String::new()
                },
                ..FeedRecord::default()
            });
        }
        for chunk in records.chunks_mut(1000) {
            repo.batch_append(&user_prefix, chunk)?;
        }
        Ok(())
    })
}
