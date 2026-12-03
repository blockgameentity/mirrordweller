//! `src/repositories/pagination.ts`.

use crate::sharedconstants::{VRCHAT_API_DEFAULT_PAGE_SIZE, VRCHAT_PROFILE_MAX_PAGES};

/// `PageRequest`: `n` is the page size, as the source names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub n: u32,
    pub offset: u32,
}

/// `CollectPagesOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectPagesOptions {
    pub page_size: u32,
    pub max_pages: u32,
}

impl Default for CollectPagesOptions {
    fn default() -> Self {
        Self {
            page_size: VRCHAT_API_DEFAULT_PAGE_SIZE,
            max_pages: VRCHAT_PROFILE_MAX_PAGES,
        }
    }
}

/// The requests `collectPages` would make, in order. The loop stops as soon as
/// a page comes back short, so a page that fills exactly never asks for the
/// next one beyond `max_pages`.
#[must_use]
pub fn page_requests(options: CollectPagesOptions) -> Vec<PageRequest> {
    let mut requests = Vec::new();
    for page in 0..options.max_pages {
        requests.push(PageRequest {
            n: options.page_size,
            offset: page * options.page_size,
        });
    }
    requests
}

/// `collectPages`: run the fetch closure until a short page or `max_pages`.
/// An empty first page ends it immediately; a page of exactly `page_size` rows
/// continues, and a closure that keeps filling runs exactly `max_pages` times.
#[must_use]
pub fn collect_pages<T, F>(mut fetch_page: F, options: CollectPagesOptions) -> Vec<T>
where
    F: FnMut(PageRequest) -> Vec<T>,
{
    let mut rows = Vec::new();
    for page in 0..options.max_pages {
        let next = fetch_page(PageRequest {
            n: options.page_size,
            offset: page * options.page_size,
        });
        let short = (next.len() as u32) < options.page_size;
        rows.extend(next);
        if short {
            break;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_api_page_size_and_the_profile_page_cap() {
        let options = CollectPagesOptions::default();
        assert_eq!(options.page_size, 100);
        assert_eq!(options.max_pages, 50);
        assert_eq!(page_requests(options).len(), 50);
        assert_eq!(
            page_requests(options)[1],
            PageRequest {
                n: 100,
                offset: 100
            }
        );
    }

    #[test]
    fn collection_stops_on_a_short_page_and_continues_on_a_full_one() {
        let options = CollectPagesOptions {
            page_size: 3,
            max_pages: 10,
        };
        let mut calls = 0;
        let rows = collect_pages(
            |request| {
                calls += 1;
                let start = request.offset;
                (start..start + if request.offset < 6 { 3 } else { 1 })
                    .map(|value| value)
                    .collect::<Vec<u32>>()
            },
            options,
        );
        assert_eq!(calls, 3);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0], 0);
        assert_eq!(rows[6], 6);
    }

    #[test]
    fn an_empty_first_page_asks_nothing_more_and_the_cap_is_respected() {
        let options = CollectPagesOptions {
            page_size: 2,
            max_pages: 2,
        };
        let mut calls = 0;
        let rows: Vec<u32> = collect_pages(
            |_| {
                calls += 1;
                Vec::new()
            },
            options,
        );
        assert_eq!(calls, 1);
        assert!(rows.is_empty());

        // A closure that always fills runs exactly `max_pages` times.
        let mut fills = 0;
        let rows = collect_pages(
            |_| {
                fills += 1;
                vec![1u32, 2]
            },
            options,
        );
        assert_eq!(fills, 2);
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn a_zero_sized_page_stops_after_one_request() {
        let options = CollectPagesOptions {
            page_size: 0,
            max_pages: 5,
        };
        let mut calls = 0;
        let rows: Vec<u32> = collect_pages(
            |_| {
                calls += 1;
                Vec::new()
            },
            options,
        );
        assert_eq!(calls, 1);
        assert!(rows.is_empty());
    }
}

