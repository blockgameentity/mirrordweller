//! Friend location rows, ported 1:1 from
//! `src/features/friends/friends-locations-rows/{normalization,names,targets}.ts`,
//! `src/features/friends/friendListDisplay.ts` and
//! `src/features/search/searchResults.ts`.

use serde_json::Value;


/// `resolveFriendLanguageRows` directly from an object map without cloning.
#[must_use]
pub fn language_rows_map(friend: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    friend
        .get("profileLanguageTags")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let object = row.as_object()?;
                    let name = object.get("name")?.as_str()?.trim().to_owned();
                    let value = object.get("value")?.as_str()?.trim().to_owned();
                    (!name.is_empty()).then_some((name, value))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `resolveFriendLanguageRows`: the profile language rows of a friend.
#[must_use]
pub fn language_rows(friend: Option<&Value>) -> Vec<(String, String)> {
    let Some(friend) = friend.and_then(Value::as_object) else {
        return Vec::new();
    };
    language_rows_map(friend)
}

#[cfg(test)]
#[path = "friends_tests.rs"]
mod tests;
