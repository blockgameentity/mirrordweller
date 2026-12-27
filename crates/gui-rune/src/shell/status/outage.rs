//! What VRChat's status page says is not working: `Realtime Networking, USA, East
//! (Washington D.C.)`, with the server regions apart, for their flags.

/// How VRChat names the places its servers are in, and the region each one is.
const PLACES: [(&str, &str); 4] =
    [("USA, West", "usw"), ("USA, East", "use"), ("Europe", "eu"), ("Japan", "jp")];

/// What is broken in words, and the regions it is broken in.
#[must_use]
pub fn split(summary: &str) -> (String, Vec<&'static str>) {
    let mut words = summary.to_owned();
    let mut regions = Vec::new();
    for (place, region) in PLACES {
        // "Europe (Amsterdam)" is a place; "Europe" in a sentence is not.
        let Some(start) = words.find(&format!("{place} (")) else { continue };
        let Some(length) = words[start..].find(')') else { continue };
        words.replace_range(start..=start + length, "");
        regions.push(region);
    }
    if regions.is_empty() {
        return (summary.to_owned(), regions);
    }
    let left: Vec<&str> = words.split(',').map(str::trim).filter(|part| !part.is_empty()).collect();
    (left.join(", "), regions)
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn regions_are_taken_out_of_the_names() {
        assert_eq!(split("Realtime Networking, USA, East (Washington D.C.)"), ("Realtime Networking".into(), vec!["use"]));
        assert_eq!(
            split("Europe (Amsterdam), API / Website, USA, West (San José), Japan (Tokyo)"),
            ("API / Website".into(), vec!["usw", "eu", "jp"])
        );
        assert_eq!(split("API, Realtime"), ("API, Realtime".into(), vec![]));
        assert_eq!(split("Trouble in Europe"), ("Trouble in Europe".into(), vec![]));
        assert_eq!(split("USA, East (Washington D.C.)"), (String::new(), vec!["use"]));
    }
}
