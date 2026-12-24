pub(crate) fn copresence_caveats() -> Vec<String> {
    vec![
        "Co-presence total_minutes can be systemically low; use it for relative sorting, not exact duration.".into(),
        "minutes_by_access is based on parse_location and can miss transition or empty locations.".into(),
    ]
}

pub(crate) fn favorite_local_caveats() -> Vec<String> {
    vec![
        "This writes only Mirrordweller local favorites and does not change the VRChat account."
            .into(),
    ]
}

pub(crate) fn fading_friends_caveats() -> Vec<String> {
    vec![
        "Fading is a relative drop in observed co-presence between two equal-length windows, not proof a friend is avoiding you.".into(),
        "Co-presence undercounts private instances and unpaired join/leave rows, so use dropPercent for ranking, not as an exact figure.".into(),
        "Only users still present in the local friend roster are considered; removed friends are excluded.".into(),
    ]
}
