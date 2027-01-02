use vrcx_0_contracts::profile_bio::ProfileBioOutput;
pub use vrcx_0_contracts::profile_bio::ProfileBioRecord;
use vrcx_0_store_fjall::repos::{FriendsRepo, ProfileBioRecord as StoredBioRecord, ProfileBioRepo};

use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

pub(crate) fn ensure_profile_bio_table(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<String, Error> {
    db.store()?;
    let owner = normalize_text(owner_user_id.as_str());
    normalize_user_table_prefix(&owner)?;
    Ok(owner)
}

pub fn profile_bio_get(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
) -> Result<Option<ProfileBioRecord>, Error> {
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(ProfileBioRepo::new(store)
            .get(&owner, &user_id)?
            .map(|rec| ProfileBioRecord {
                bio: rec.bio,
                bio_links: rec.bio_links,
                checked_at: rec.checked_at,
            }))
    })
}

pub fn profile_bio_upsert(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
    record: &ProfileBioRecord,
) -> Result<(), Error> {
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    let user_id = require_user_id(user_id)?;
    let stored = StoredBioRecord {
        user_id,
        bio: record.bio.clone(),
        bio_links: record.bio_links.clone(),
        checked_at: record.checked_at.clone(),
    };
    db.with_store(|store| {
        ProfileBioRepo::new(store).upsert(&owner, &stored)?;
        Ok(())
    })
}

pub fn profile_bio_mark_checked(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
    checked_at: &str,
) -> Result<(), Error> {
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    let user_id = require_user_id(user_id)?;
    db.with_store(|store| {
        let repo = ProfileBioRepo::new(store);
        let mut rec = repo.get(&owner, &user_id)?.unwrap_or(StoredBioRecord {
            user_id,
            bio: String::new(),
            bio_links: Vec::new(),
            checked_at: String::new(),
        });
        rec.checked_at = checked_at.to_string();
        repo.upsert(&owner, &rec)?;
        Ok(())
    })
}

pub fn profile_bio_next_stale_friend(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    checked_before: &str,
) -> Result<Option<String>, Error> {
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    db.with_store(|store| {
        let mut friends = FriendsRepo::new(store).list_current(&owner)?;
        let bio_repo = ProfileBioRepo::new(store);
        let mut candidates = Vec::new();
        for friend in friends.drain(..) {
            let checked_at = bio_repo
                .get(&owner, &friend.user_id)?
                .map(|r| r.checked_at)
                .unwrap_or_default();
            if checked_at.is_empty() || checked_at.as_str() < checked_before {
                let has_checked = !checked_at.is_empty();
                candidates.push((
                    has_checked,
                    checked_at,
                    friend.friend_number,
                    friend.user_id,
                ));
            }
        }
        candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        Ok(candidates.into_iter().next().map(|(_, _, _, id)| id))
    })
}

pub fn profile_bio_checked_at_list(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<(String, String)>, Error> {
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    db.with_store(|store| {
        Ok(ProfileBioRepo::new(store)
            .list(&owner)?
            .into_iter()
            .filter(|rec| !rec.checked_at.is_empty())
            .map(|rec| (rec.user_id, rec.checked_at))
            .collect())
    })
}

pub fn profile_bio_list(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<ProfileBioOutput>, Error> {
    if normalize_text(owner_user_id.as_str()).is_empty() {
        return Ok(Vec::new());
    }
    let owner = ensure_profile_bio_table(db, owner_user_id)?;
    db.with_store(|store| {
        Ok(ProfileBioRepo::new(store)
            .list(&owner)?
            .into_iter()
            .filter(|rec| !rec.bio.is_empty() || !rec.bio_links.is_empty())
            .map(|rec| ProfileBioOutput {
                user_id: rec.user_id,
                bio: rec.bio,
                bio_links: rec.bio_links,
            })
            .collect())
    })
}

fn require_user_id(user_id: &str) -> Result<String, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Err(Error::InvalidData("profile bio requires a user id".into()));
    }
    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use vrcx_0_contracts::friend_log::{FriendLogCurrentEntryInput, FriendLogUpsertOptionsInput};

    use super::*;
    use crate::friends::friend_log_upsert_current;

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(name: &str) -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "vrcx-0-profile-bio-{name}-{}-{nonce}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn owner() -> OwnerId {
        OwnerId::new("usr_owner")
    }

    fn add_friend(db: &DatabaseService, user_id: &str, friend_number: i64) {
        friend_log_upsert_current(
            db,
            owner().as_str().to_string(),
            FriendLogCurrentEntryInput {
                user_id: user_id.into(),
                display_name: format!("{user_id} name"),
                trust_level: None,
                friend_number: friend_number.into(),
            },
            FriendLogUpsertOptionsInput::default(),
        )
        .unwrap();
    }

    fn record(bio: &str, checked_at: &str) -> ProfileBioRecord {
        ProfileBioRecord {
            bio: bio.into(),
            bio_links: Vec::new(),
            checked_at: checked_at.into(),
        }
    }

    #[test]
    fn list_returns_bios_and_links_for_the_owner() {
        let dir = TestDir::new("list");
        let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();
        profile_bio_upsert(
            &db,
            &owner(),
            "usr_friend",
            &ProfileBioRecord {
                bio_links: vec!["https://a.example".into()],
                ..record("hello", "2026-09-18T00:00:00Z")
            },
        )
        .unwrap();
        profile_bio_mark_checked(&db, &owner(), "usr_empty", "2026-09-18T00:00:00Z").unwrap();

        let rows = profile_bio_list(&db, &owner()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].user_id, "usr_friend");
        assert_eq!(rows[0].bio, "hello");
        assert_eq!(rows[0].bio_links, vec!["https://a.example".to_string()]);
        assert_eq!(
            profile_bio_get(&db, &owner(), "usr_friend")
                .unwrap()
                .unwrap()
                .bio_links,
            vec!["https://a.example".to_string()]
        );
        assert!(profile_bio_list(&db, &OwnerId::new("usr_other"))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn upsert_mark_checked_and_get_round_trip_per_owner() {
        let dir = TestDir::new("round-trip");
        let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();

        assert_eq!(profile_bio_get(&db, &owner(), "usr_friend").unwrap(), None);
        profile_bio_upsert(
            &db,
            &owner(),
            "usr_friend",
            &record("hello", "2026-09-18T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(
            profile_bio_get(&db, &owner(), "usr_friend").unwrap(),
            Some(record("hello", "2026-09-18T00:00:00Z"))
        );

        profile_bio_mark_checked(&db, &owner(), "usr_friend", "2026-09-19T00:00:00Z").unwrap();
        assert_eq!(
            profile_bio_get(&db, &owner(), "usr_friend").unwrap(),
            Some(record("hello", "2026-09-19T00:00:00Z"))
        );
        profile_bio_mark_checked(&db, &owner(), "usr_new", "2026-09-19T00:00:00Z").unwrap();
        assert_eq!(
            profile_bio_get(&db, &owner(), "usr_new").unwrap(),
            Some(record("", "2026-09-19T00:00:00Z"))
        );
        assert_eq!(
            profile_bio_get(&db, &OwnerId::new("usr_other"), "usr_friend").unwrap(),
            None
        );
    }

    #[test]
    fn next_stale_friend_prefers_never_checked_then_oldest_and_skips_fresh_rows() {
        let dir = TestDir::new("next-stale");
        let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();
        add_friend(&db, "usr_fresh", 1);
        add_friend(&db, "usr_old", 2);
        add_friend(&db, "usr_new", 3);
        profile_bio_upsert(
            &db,
            &owner(),
            "usr_fresh",
            &record("", "2026-09-18T11:00:00Z"),
        )
        .unwrap();
        profile_bio_upsert(
            &db,
            &owner(),
            "usr_old",
            &record("", "2026-09-17T00:00:00Z"),
        )
        .unwrap();
        profile_bio_upsert(
            &db,
            &owner(),
            "usr_gone",
            &record("", "2026-01-01T00:00:00Z"),
        )
        .unwrap();

        let before = "2026-09-18T00:00:00Z";
        assert_eq!(
            profile_bio_next_stale_friend(&db, &owner(), before).unwrap(),
            Some("usr_new".into())
        );

        profile_bio_mark_checked(&db, &owner(), "usr_new", "2026-09-18T12:00:00Z").unwrap();
        assert_eq!(
            profile_bio_next_stale_friend(&db, &owner(), before).unwrap(),
            Some("usr_old".into())
        );

        profile_bio_mark_checked(&db, &owner(), "usr_old", "2026-09-18T12:00:01Z").unwrap();
        assert_eq!(
            profile_bio_next_stale_friend(&db, &owner(), before).unwrap(),
            None
        );
    }
}
