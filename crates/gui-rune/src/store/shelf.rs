//! The people, worlds, groups and avatars opened last, so that going back to one
//! shows it at once while the newer answer is on its way.

use std::time::{Duration, Instant};

/// How many are kept; a profile with its lists is a few hundred kilobytes.
const KEPT: usize = 16;
/// Older ones are not worth showing.
const LIFE: Duration = Duration::from_secs(600);
/// Younger ones are not asked for again.
const FRESH: Duration = Duration::from_secs(60);

/// By then every answer about something opened is in, or will not come.
pub const SETTLED: Duration = Duration::from_secs(8);

#[derive(Debug, Clone)]
struct Item<T> {
    id: String,
    at: Instant,
    /// All of it was read, rather than the head fetched ahead of a click.
    whole: bool,
    value: T,
}

#[derive(Debug, Clone)]
pub struct Shelf<T> {
    items: Vec<Item<T>>,
}

impl<T> Default for Shelf<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> Shelf<T> {
    /// Puts `value` away, read at `at`.
    pub fn put(&mut self, id: &str, at: Instant, whole: bool, value: T) {
        self.items.retain(|item| item.id != id && item.at.elapsed() < LIFE);
        if self.items.len() >= KEPT {
            self.items.remove(0);
        }
        self.items.push(Item { id: id.to_owned(), at, whole, value });
    }

    /// Takes `id` out, with when it was read and whether it can do without asking again.
    pub fn take(&mut self, id: &str) -> Option<(T, Instant, bool)> {
        let at = self.items.iter().position(|item| item.id == id)?;
        let item = self.items.remove(at);
        let age = item.at.elapsed();
        (age < LIFE).then(|| (item.value, item.at, item.whole && age < FRESH))
    }

    /// Whether `id` is here and young.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.items.iter().any(|item| item.id == id && item.at.elapsed() < FRESH)
    }

    pub fn sweep(&mut self) {
        if self.items.iter().any(|item| item.at.elapsed() >= LIFE) {
            self.items.retain(|item| item.at.elapsed() < LIFE);
            self.items.shrink_to_fit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_makes_room_and_what_was_fetched_ahead_is_asked_for_again() {
        let (mut shelf, now) = (Shelf::default(), Instant::now());
        for n in 0..=KEPT {
            shelf.put(&n.to_string(), now, n != 1, n);
        }
        assert!(shelf.take("0").is_none());
        assert!(matches!(shelf.take("1"), Some((1, _, false))));
        assert!(matches!(shelf.take("2"), Some((2, _, true))));
        assert!(!shelf.has("2") && shelf.has("3"));
    }

    #[test]
    fn what_is_too_old_is_not_shown() {
        let Some(old) = Instant::now().checked_sub(LIFE) else { return };
        let mut shelf = Shelf::default();
        shelf.put("a", old, true, 1);
        assert!(!shelf.has("a") && shelf.take("a").is_none());
        shelf.put("a", old, true, 1);
        shelf.sweep();
        assert!(shelf.items.is_empty());
    }
}
