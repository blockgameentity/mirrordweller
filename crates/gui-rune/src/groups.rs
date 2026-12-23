//! Group ordering and login display, ported 1:1 from
//! `src/features/my-groups/myGroupsOrder.ts` and
//! `src/features/auth/loginDisplay.ts`.

/// `normalizeGroupOrder`: keeps the stored order for ids that still exist,
/// drops duplicates and unknown ids, then appends the missing ones.
#[must_use]
pub fn normalize_group_order(order: &[String], group_ids: &[String]) -> Vec<String> {
    let valid: std::collections::BTreeSet<&str> = group_ids.iter().map(String::as_str).collect();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut normalized: Vec<String> = Vec::with_capacity(group_ids.len());

    for group_id in order {
        if valid.contains(group_id.as_str()) && !seen.contains(group_id) {
            normalized.push(group_id.clone());
            seen.insert(group_id.clone());
        }
    }
    for group_id in group_ids {
        if !seen.contains(group_id) {
            normalized.push(group_id.clone());
            seen.insert(group_id.clone());
        }
    }
    normalized
}

/// `moveGroupInOrder`: the new order, or `None` when the move is a no-op or
/// out of range.
#[must_use]
pub fn move_group_in_order(order: &[String], group_id: &str, to_index: usize) -> Option<Vec<String>> {
    let from_index = order.iter().position(|id| id == group_id)?;
    if to_index >= order.len() || from_index == to_index {
        return None;
    }
    let mut next = order.to_vec();
    let moved = next.remove(from_index);
    next.insert(to_index, moved);
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn the_stored_order_wins_for_ids_that_still_exist() {
        let order = ids(&["g_b", "g_gone", "g_a"]);
        let group_ids = ids(&["g_a", "g_b", "g_c"]);
        assert_eq!(
            normalize_group_order(&order, &group_ids),
            ids(&["g_b", "g_a", "g_c"])
        );
    }

    #[test]
    fn duplicates_and_unknown_ids_are_dropped() {
        let order = ids(&["g_a", "g_a", "nope", ""]);
        let group_ids = ids(&["g_a"]);
        assert_eq!(normalize_group_order(&order, &group_ids), ids(&["g_a"]));
    }

    #[test]
    fn an_empty_order_falls_back_to_the_group_ids() {
        let group_ids = ids(&["g_c", "g_a"]);
        assert_eq!(normalize_group_order(&[], &group_ids), group_ids);
        assert_eq!(normalize_group_order(&ids(&[]), &[]), Vec::<String>::new());
    }

    #[test]
    fn moving_a_group_reorders_in_place() {
        let order = ids(&["a", "b", "c", "d"]);
        assert_eq!(
            move_group_in_order(&order, "a", 2).expect("moved"),
            ids(&["b", "c", "a", "d"])
        );
        assert_eq!(
            move_group_in_order(&order, "d", 0).expect("moved"),
            ids(&["d", "a", "b", "c"])
        );
        // Moving to the last index works.
        assert_eq!(
            move_group_in_order(&order, "a", 3).expect("moved"),
            ids(&["b", "c", "d", "a"])
        );
    }

    #[test]
    fn invalid_moves_return_none() {
        let order = ids(&["a", "b", "c"]);
        // Not present.
        assert!(move_group_in_order(&order, "z", 0).is_none());
        // Out of range.
        assert!(move_group_in_order(&order, "a", 3).is_none());
        assert!(move_group_in_order(&order, "a", usize::MAX).is_none());
        // Same position.
        assert!(move_group_in_order(&order, "a", 0).is_none());
        // Empty list.
        assert!(move_group_in_order(&[], "a", 0).is_none());
    }

}
