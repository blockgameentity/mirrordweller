//! The bulk request for world and avatar details.

use std::collections::BTreeMap;

use serde_json::Value;
use vrcx_0_application::favorites::{FavoriteDetailsHydrateInput, FavoriteDetailsHydrateKind};

use crate::favorites::Kind;
use crate::state::State;

struct Found {
    details: BTreeMap<String, Value>,
    availability: BTreeMap<String, String>,
}

pub fn run(
    s: &mut State,
    kind: Kind,
    remote: Vec<String>,
    wanted: Vec<String>,
    avatar_tags: Vec<String>,
    group_tags: Vec<String>,
) {
    let input = FavoriteDetailsHydrateInput {
        kind: match kind {
            Kind::World => FavoriteDetailsHydrateKind::World,
            _ => FavoriteDetailsHydrateKind::Avatar,
        },
        favorite_ids: remote,
        requested_ids: wanted.clone(),
        avatar_tags,
        group_tags,
    };
    s.backend.call(
        "app__favorite_details_hydrate",
        move |host| async move {
            let output = host
                .hydrate_favorite_details(input)
                .await
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(Found {
                details: output
                    .details_by_id
                    .into_iter()
                    .map(|(id, detail)| (id, detail.into_value()))
                    .collect(),
                availability: output.availability_by_id.into_iter().collect(),
            })
        },
        move |s, result: Result<Found, String>, _| {
            let details = &mut s.features.favorites.details;
            match result {
                Ok(found) => {
                    details.by_id.extend(found.details);
                    details.availability.extend(found.availability);
                    details.done.extend(wanted.iter().cloned());
                    if kind == Kind::Avatar {
                        let missing: Vec<String> = wanted
                            .into_iter()
                            .filter(|id| {
                                !details.by_id.get(id).is_some_and(super::details::displayable)
                            })
                            .collect();
                        for id in missing {
                            super::details::avatar_fallback(s, id);
                        }
                    }
                }
                Err(error) => {
                    // Asking again is allowed once something else changes.
                    for id in &wanted {
                        details.requested.remove(id);
                    }
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}
