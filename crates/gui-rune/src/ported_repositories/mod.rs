//! Ported repository logic.

pub mod configkeys;

/// `collectPages` from `pagination.ts`, minus the async: the page loop the
/// API paging uses, with the same defaults and the same early stop.
pub mod pagination;
