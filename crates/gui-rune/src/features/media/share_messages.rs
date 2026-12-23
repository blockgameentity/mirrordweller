//! What a shared screenshot says, grouped by the world it was taken in.

use vrcx_0_core::screenshots::{
    ScreenshotShareEmbed, ScreenshotShareEmbedField, ScreenshotShareFacts, ScreenshotShareFields,
    ScreenshotShareMessage,
};

use crate::i18n::{display, display_with};

const MAX_PEOPLE: usize = 20;

pub use crate::i18n::duration::text as duration;

fn fields_of(
    group: &[&ScreenshotShareFacts],
    fields: &ScreenshotShareFields,
) -> Vec<ScreenshotShareEmbedField> {
    let field = |key: &str, value: String, inline| ScreenshotShareEmbedField {
        name: display(key),
        value,
        inline,
    };
    let mut out = Vec::new();
    let count = group.iter().filter_map(|fact| fact.player_count).max();
    if let Some(count) = count.filter(|_| fields.player_count) {
        out.push(field("view.tools.screenshot_share.embed.player_count", count.to_string(), true));
    }
    let stay = group.iter().find_map(|fact| fact.stay);
    if let Some(stay) = stay.filter(|_| fields.stay) {
        let key = if stay.ongoing {
            "view.tools.screenshot_share.embed.stay_ongoing"
        } else {
            "view.tools.screenshot_share.embed.stay_total"
        };
        let value = display_with(key, &[("duration", &duration(stay.ms))]);
        out.push(field("view.tools.screenshot_share.embed.stay", value, true));
    }
    let mut names: Vec<&str> = Vec::new();
    for name in group.iter().flat_map(|fact| &fact.people) {
        if fields.people && !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    if !names.is_empty() {
        let mut value = names[..names.len().min(MAX_PEOPLE)].join(", ");
        if names.len() > MAX_PEOPLE {
            value.push(' ');
            value.push_str(&display_with(
                "view.tools.screenshot_share.embed.more_people",
                &[("count", &(names.len() - MAX_PEOPLE).to_string())],
            ));
        }
        out.push(field("view.tools.screenshot_share.embed.people", value, false));
    }
    out
}

fn message(
    group: &[&ScreenshotShareFacts],
    fields: &ScreenshotShareFields,
) -> ScreenshotShareMessage {
    let first = group[0];
    let world = first.world_name.clone().filter(|name| fields.world && !name.is_empty());
    let taken = if fields.time { first.captured_at_ms } else { 0 };
    let extra = fields_of(group, fields);
    let embed = (world.is_some() || !extra.is_empty()).then(|| ScreenshotShareEmbed {
        url: world
            .as_ref()
            .and(first.world_id.as_deref())
            .filter(|id| !id.is_empty())
            .map(crate::vrchatweburls::world_url),
        title: world,
        timestamp: chrono::DateTime::from_timestamp_millis(taken)
            .filter(|_| taken > 0)
            .map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
        fields: extra,
    });
    let content = if embed.is_none() && taken > 0 {
        format!("<t:{}:f>", taken / 1000)
    } else {
        String::new()
    };
    ScreenshotShareMessage {
        paths: group.iter().map(|fact| fact.path.clone()).collect(),
        content,
        embed,
        spoiler: fields.spoiler,
        metadata: fields.metadata,
        compression: fields.compression,
        print_captions: Vec::new(),
    }
}

/// One message for each run of pictures from the same world, oldest first.
pub fn build(
    facts: &[ScreenshotShareFacts],
    fields: &ScreenshotShareFields,
) -> Vec<ScreenshotShareMessage> {
    let mut sorted: Vec<&ScreenshotShareFacts> = facts.iter().collect();
    sorted.sort_by_key(|fact| fact.captured_at_ms);
    sorted
        .chunk_by(|left, right| left.world_id == right.world_id)
        .map(|group| message(group, fields))
        .collect()
}

/// The text for a failure; hosts put a code after the last `": "`.
pub fn error_text(message: &str) -> String {
    let code = message.rsplit(": ").next().unwrap_or(message);
    if let Some(status) = code.strip_prefix("http").filter(|status| {
        !status.is_empty() && status.bytes().all(|byte| byte.is_ascii_digit())
    }) {
        return display_with("view.tools.screenshot_share.error.http", &[("status", status)]);
    }
    let key = match code {
        "invalid" => "invalid",
        "tooLarge" => "too_large",
        "rateLimited" => "rate_limited",
        "network" => "network",
        "file" => "file",
        _ => return message.to_owned(),
    };
    display(&format!("view.tools.screenshot_share.error.{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(path: &str, world: &str, at: i64, people: &[&str]) -> ScreenshotShareFacts {
        ScreenshotShareFacts {
            path: path.into(),
            world_id: Some(world.into()),
            world_name: Some(format!("name of {world}")),
            world_author_name: None,
            author_name: None,
            captured_at_ms: at,
            people: people.iter().map(|name| (*name).to_owned()).collect(),
            player_count: Some(at),
            stay: None,
        }
    }

    #[test]
    fn groups_consecutive_worlds_and_lists_people_once() {
        let facts = [
            fact("c", "wrld_b", 3000, &[]),
            fact("a", "wrld_a", 1000, &["x", "y"]),
            fact("b", "wrld_a", 2000, &["y"]),
        ];
        let fields = ScreenshotShareFields { people: true, ..Default::default() };
        let messages = build(&facts, &fields);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].paths, ["a", "b"]);
        let embed = messages[0].embed.as_ref().unwrap();
        assert_eq!(embed.title.as_deref(), Some("name of wrld_a"));
        assert_eq!(embed.fields[0].value, "2000");
        assert_eq!(embed.fields[1].value, "x, y");
    }

    #[test]
    fn says_only_the_time_when_there_is_nothing_else() {
        let fields = ScreenshotShareFields {
            world: false,
            player_count: false,
            ..Default::default()
        };
        let messages = build(&[fact("a", "wrld_a", 5000, &[])], &fields);
        assert!(messages[0].embed.is_none());
        assert_eq!(messages[0].content, "<t:5:f>");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(3_900_000), "1h 5m");
        assert_eq!(duration(9_000), "9s");
    }
}
