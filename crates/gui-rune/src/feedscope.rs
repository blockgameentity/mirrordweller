//! `src/shared/utils/feedRouteScope.ts`: the `user` query entries the feed
//! route carries, and the route those entries build.

/// `FEED_USER_QUERY_KEY`.
pub const FEED_USER_QUERY_KEY: &str = "user";

/// `normalizeUserIds`: trimmed, non-empty, de-duplicated, order kept.
#[must_use]
pub fn normalize_user_ids<I, S>(user_ids: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out: Vec<String> = Vec::new();
    for id in user_ids {
        let id = id.as_ref().trim().to_owned();
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `readFeedRouteUserIds`: every `user` value, normalised. The caller supplies
/// the query pairs in the order the URL has them, because `getAll` keeps that
/// order and `normalizeUserIds` depends on it.
#[must_use]
pub fn read_feed_route_user_ids<'a, I>(query: I) -> Vec<String>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    normalize_user_ids(
        query
            .into_iter()
            .filter(|(key, _)| *key == FEED_USER_QUERY_KEY)
            .map(|(_, value)| value),
    )
}

/// `withFeedRouteUserIds`: the given pairs with every `user` entry replaced by
/// the normalised ids, in their original positions relative to other keys.
#[must_use]
pub fn with_feed_route_user_ids<'a, I>(query: I, user_ids: &[&str]) -> Vec<(String, String)>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut out: Vec<(String, String)> = Vec::new();
    for (key, value) in query {
        if key != FEED_USER_QUERY_KEY {
            out.push((key.to_owned(), value.to_owned()));
        }
    }
    for id in normalize_user_ids(user_ids) {
        out.push((FEED_USER_QUERY_KEY.to_owned(), id));
    }
    out
}

/// `buildFeedRoute`: `/feed?feedView=table&user=…`, or `/feed` when there is
/// no scope. The pairs are rendered in the order `URLSearchParams` appends
/// them, `feedView` first.
#[must_use]
pub fn build_feed_route(user_ids: &[&str]) -> String {
    let mut params: Vec<(String, String)> = vec![("feedView".to_owned(), "table".to_owned())];
    params.extend(with_feed_route_user_ids(std::iter::empty(), user_ids));
    if params.is_empty() {
        return "/feed".to_owned();
    }
    let query = params
        .iter()
        .map(|(key, value)| format!("{}={}", crate::percent::encode_component(key), crate::percent::encode_component(value)))
        .collect::<Vec<_>>()
        .join("&");
    if query.is_empty() {
        "/feed".to_owned()
    } else {
        format!("/feed?{query}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_trimmed_deduplicated_and_empties_dropped() {
        assert_eq!(
            normalize_user_ids([" usr_a ", "usr_b", "usr_a", "", "   "]),
            vec!["usr_a", "usr_b"]
        );
        assert!(normalize_user_ids(Vec::<String>::new()).is_empty());
    }

    #[test]
    fn reading_takes_only_user_entries_in_url_order() {
        let query = [
            ("feedView", "table"),
            ("user", " usr_b "),
            ("other", "x"),
            ("user", "usr_a"),
            ("user", "usr_b"),
        ];
        assert_eq!(read_feed_route_user_ids(query), vec!["usr_b", "usr_a"]);
        assert!(read_feed_route_user_ids(Vec::<(&str, &str)>::new()).is_empty());
    }

    #[test]
    fn writing_drops_the_old_scope_and_appends_the_new_one() {
        let query = [("feedView", "table"), ("user", "usr_old")];
        assert_eq!(
            with_feed_route_user_ids(query, &["usr_a", "usr_a"]),
            vec![
                ("feedView".to_owned(), "table".to_owned()),
                ("user".to_owned(), "usr_a".to_owned()),
            ]
        );
    }

    #[test]
    fn the_route_always_carries_the_table_view_and_no_scope_when_empty() {
        assert_eq!(build_feed_route(&[]), "/feed?feedView=table");
        assert_eq!(
            build_feed_route(&["usr_a"]),
            "/feed?feedView=table&user=usr_a"
        );
        // Values are percent-encoded, so a separator in an id cannot leak out.
        assert_eq!(
            build_feed_route(&["a&b"]),
            "/feed?feedView=table&user=a%26b"
        );
    }
}

