use vrcx_0_store_fjall::keys::{
    decode_ts_key_tail, parse_iso_to_ms, secondary_ts_prefix, tagged_ts_key, tags,
};
use vrcx_0_store_fjall::repos::{FeedKind, FeedRecord, FeedRepo};
use vrcx_0_store_fjall::{FjallStore, Partition, WriteBatch};

use crate::Error;

use super::types::SelfProfileObservation;

pub(crate) fn observe_self_profile_field(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    observation: &SelfProfileObservation,
) -> Result<u64, Error> {
    let field = observation.field.as_str();
    let prefix = secondary_ts_prefix(tags::IDX_KIND, owner, FeedKind::SelfProfile.as_str());
    let mut previous_value: Option<String> = None;
    for (k, _) in store.scan_prefix_raw(Partition::Feed, prefix)? {
        let Some((ts, seq)) = decode_ts_key_tail(&k) else {
            continue;
        };
        let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
        if let Some(rec) = store.get_typed::<FeedRecord>(Partition::Feed, pk)? {
            if rec.event_type == field {
                previous_value = Some(rec.bio);
                break;
            }
        }
    }
    if previous_value.as_deref() == Some(observation.value.as_str()) {
        return Ok(0);
    }
    let rec = FeedRecord {
        seq: store.next_live_seq()?,
        kind: Some(FeedKind::SelfProfile),
        created_at: observation.observed_at.clone(),
        created_at_ms: parse_iso_to_ms(&observation.observed_at),
        user_id: owner.to_owned(),
        event_type: field.to_owned(),
        bio: observation.value.clone(),
        previous_bio: previous_value.unwrap_or_default(),
        ..FeedRecord::default()
    };
    FeedRepo::new(store).write_to_batch(batch, owner, &rec)?;
    Ok(1)
}
