//! The record of past instances as plain data: searching and sorting.

pub(super) use crate::features::worlds::visit::{Visit, ms};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Sort {
    /// As recorded.
    None,
    Creator,
    #[default]
    Date,
    Duration,
    Location,
}

fn matches(visit: &Visit, owner_name: &str, needle: &str) -> bool {
    let owner_id = visit.owner().map(|(_, id)| id).unwrap_or_default();
    [
        &visit.created_at,
        &visit.location,
        &visit.world_name,
        &visit.group_name,
        owner_name,
        &owner_id,
    ]
    .join(" ")
    .to_lowercase()
    .contains(needle)
}

/// The indexes of the visits to draw.
pub(super) fn shown(
    visits: &[Visit],
    query: &str,
    sort: Sort,
    descending: bool,
    owner_name: impl Fn(&Visit) -> String,
) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let mut at: Vec<usize> = (0..visits.len())
        .filter(|&i| {
            needle.is_empty() || matches(&visits[i], &owner_name(&visits[i]), &needle)
        })
        .collect();
    if sort == Sort::None {
        return at;
    }
    let place = |visit: &Visit| {
        format!("{} {} {}", visit.world_name, visit.group_name, visit.location).to_lowercase()
    };
    at.sort_by(|&a, &b| {
        let (a, b) = (&visits[a], &visits[b]);
        let order = match sort {
            Sort::Duration => a.time.cmp(&b.time),
            Sort::Location => place(a).cmp(&place(b)),
            Sort::Creator => owner_name(a).to_lowercase().cmp(&owner_name(b).to_lowercase()),
            Sort::Date | Sort::None => std::cmp::Ordering::Equal,
        };
        let order = order.then_with(|| ms(&a.created_at).cmp(&ms(&b.created_at)));
        if descending {
            order.reverse()
        } else {
            order
        }
    });
    at
}

