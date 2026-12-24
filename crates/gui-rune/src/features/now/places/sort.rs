//! React's sidebar sort methods.

use std::cmp::Ordering;

use super::model::{Bucket, Person, Spot};
use crate::presence::sort_status;

/// Descending, and only when both are known.
fn newest_first<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => b.cmp(&a),
        _ => Ordering::Equal,
    }
}

/// React's `compareActivityValues`: newest first, an empty value before all.
fn activity(a: &str, b: &str) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => b.cmp(a),
    }
}

fn compare_by(method: &str, a: &Person, b: &Person) -> Ordering {
    let both_online = a.bucket == Bucket::Online && b.bucket == Bucket::Online;
    match method {
        "Sort Alphabetically" => {
            if !a.lower_name.is_empty() && !b.lower_name.is_empty() {
                a.lower_name.cmp(&b.lower_name)
            } else {
                a.name.to_lowercase().cmp(&b.name.to_lowercase())
            }
        }
        "Sort Private to Bottom" => (a.spot == Spot::Private).cmp(&(b.spot == Spot::Private)),
        "Sort by Status" => (a.bucket == Bucket::Offline)
            .cmp(&(b.bucket == Bucket::Offline))
            .then_with(|| sort_status(&a.status, &b.status).cmp(&0)),
        "Sort by Last Active" if both_online => {
            if a.online_since.is_some() && a.online_since == b.online_since {
                activity(&a.last_login, &b.last_login)
            } else {
                newest_first(a.online_since, b.online_since)
            }
        }
        "Sort by Last Active" => activity(&a.last_activity, &b.last_activity),
        "Sort by Last Seen" => a
            .last_seen
            .is_empty()
            .cmp(&b.last_seen.is_empty())
            .then_with(|| activity(&a.last_seen, &b.last_seen)),
        "Sort by Time in Instance" => a.pending_offline.cmp(&b.pending_offline).then_with(|| {
            if !both_online || a.pending_offline {
                return Ordering::Equal;
            }
            b.traveling.cmp(&a.traveling).then_with(|| {
                if a.traveling {
                    Ordering::Equal
                } else {
                    newest_first(a.since_ms, b.since_ms)
                }
            })
        }),
        "Sort by Location" if both_online => {
            a.place().unwrap_or_default().cmp(b.place().unwrap_or_default())
        }
        _ => Ordering::Equal,
    }
}

pub fn sort(people: &mut [&Person], methods: &[String]) {
    people.sort_by(|a, b| {
        methods
            .iter()
            .map(|method| compare_by(method, a, b))
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    });
}

/// The website list puts "join me" before plain "active" and so on.
fn active_rank(status: &str) -> &str {
    match status {
        "join me" | "ask me" | "busy" => status,
        _ => "active",
    }
}

pub fn sort_active(people: &mut [&Person], methods: &[String]) {
    sort(people, methods);
    people.sort_by(|a, b| sort_status(active_rank(&a.status), active_rank(&b.status)).cmp(&0));
}

