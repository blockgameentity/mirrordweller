mod caveats;
mod copresence;
mod fading;
mod helpers;
mod types;
mod world_friend_visits;
mod worlds;

pub use copresence::get_copresence_summary;
pub use fading::get_fading_friends;
pub(crate) use helpers::current_friend_id_set;
pub use helpers::normalize_access_bucket;
pub use types::{
    CopresenceAudience, CopresenceGroupBy, CopresenceOrderBy, CopresenceSummaryInput,
    CopresenceSummaryOutput, CopresenceSummaryRow, FadingFriendRow, FadingFriendsInput,
    FadingFriendsOutput, FavoriteAction, FavoriteLocalInput, FavoriteOutput, TimeWindow,
};
pub use vrcx_0_contracts::feed::{
    WorldFriendVisitRow, WorldFriendVisitsOutput, WorldRecentFriendCountRow,
};
pub use world_friend_visits::{get_world_friend_visits, get_world_recent_friend_counts};
pub use worlds::favorite_local;

#[cfg(test)]
mod copresence_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod world_friend_visits_tests;
#[cfg(test)]
mod worlds_tests;
