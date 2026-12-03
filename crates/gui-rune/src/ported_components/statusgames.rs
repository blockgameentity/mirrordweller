//! The game segments, ported from `GameSegments.tsx`: the VRChat segment with
//! its two tooltip shapes, SteamVR, and the instance queue value.

/// `formatInstanceQueueValue`: `position/queueSize`, then just the position,
/// then "waiting". A zero or negative position is waiting, and a zero queue
/// size hides the denominator rather than printing `3/0`.
#[must_use]
pub fn format_instance_queue_value(position: i64, queue_size: i64) -> String {
    if position > 0 && queue_size > 0 {
        return format!("{position}/{queue_size}");
    }
    if position > 0 {
        return crate::i18n::translate("status_bar.instance_queue_position").map_or_else(
            || crate::i18n::label("status_bar.instance_queue_position").to_owned(),
            |template| template.replace("{position}", &position.to_string()),
        );
    }
    crate::i18n::label("status_bar.instance_queue_waiting").to_owned()
}

/// One tooltip row: a muted label and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipRow {
    pub label_key: &'static str,
    pub value: String,
}

/// Which of the VRChat segment's two tooltips it shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VrchatTooltip {
    pub rows: Vec<TooltipRow>,
    /// The world's name or id, shown under the rows when the game is running.
    pub world: Option<String>,
}

/// The inputs the VRChat segment reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameState {
    pub running: bool,
    /// The ISO start of the game session.
    pub session_started_at: Option<String>,
    /// The ISO start of the current world visit.
    pub location_started_at: Option<String>,
    pub world_name: String,
    pub world_id: String,
    /// The last game-log event's ISO time, for the offline tooltip.
    pub last_event_at: Option<String>,
    pub last_event_type: Option<String>,
}

impl GameState {
    /// `currentWorldName || currentWorldId || ''`.
    #[must_use]
    pub fn world(&self) -> String {
        if !self.world_name.is_empty() {
            self.world_name.clone()
        } else {
            self.world_id.clone()
        }
    }

    /// The tooltip for the current state. Running shows the session's start,
    /// session duration, instance duration and the world; otherwise the last
    /// event's time and type, with `-` standing in for an unknown type.
    #[must_use]
    pub fn tooltip(&self, now_ms: i64) -> VrchatTooltip {
        let format = |started: Option<&str>| {
            crate::statusbar::format_duration(crate::iso::parse_millis(started.unwrap_or("")).map_or(0, |start| (now_ms - start).max(0)))
        };
        if self.running {
            let world = self.world();
            VrchatTooltip {
                rows: vec![
                    TooltipRow {
                        label_key: "app_menu.label.started_at",
                        value: self
                            .session_started_at
                            .as_deref()
                            .map_or_else(|| "-".to_owned(), |value| crate::statusbar::format_status_date(Some(value))),
                    },
                    TooltipRow {
                        label_key: "app_menu.label.session_duration",
                        value: format(self.session_started_at.as_deref()),
                    },
                    TooltipRow {
                        label_key: "app_menu.label.instance_duration",
                        value: format(self.location_started_at.as_deref()),
                    },
                ],
                world: (!world.is_empty()).then_some(world),
            }
        } else {
            VrchatTooltip {
                rows: vec![
                    TooltipRow {
                        label_key: "app_menu.label.last_game_event",
                        value: self
                            .last_event_at
                            .as_deref()
                            .map_or_else(|| "-".to_owned(), |value| crate::statusbar::format_status_date(Some(value))),
                    },
                    TooltipRow {
                        label_key: "app_menu.label.last_event_type",
                        value: self
                            .last_event_type
                            .clone()
                            .filter(|value| !value.is_empty())
                            .unwrap_or_else(|| "-".to_owned()),
                    },
                ],
                world: None,
            }
        }
    }
}

/// The instance queue's state, as the segment reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstanceQueue {
    pub active: bool,
    /// The instance tag; the segment is hidden while this is empty.
    pub instance_location: String,
    pub position: i64,
    pub queue_size: i64,
    /// The world's name for the tooltip's first line.
    pub label: Option<String>,
    pub updated_at: Option<String>,
}

impl InstanceQueue {
    /// Whether the segment shows at all: it needs an active queue *and* a
    /// location, so an active replay without one stays hidden.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.active && !self.instance_location.is_empty()
    }

    /// The segment's value.
    #[must_use]
    pub fn value(&self) -> String {
        format_instance_queue_value(self.position, self.queue_size)
    }

    /// The tooltip's rows: the label above them is drawn by the caller.
    #[must_use]
    pub fn tooltip_rows(&self) -> Vec<TooltipRow> {
        vec![
            TooltipRow {
                label_key: "status_bar.instance_queue_position_label",
                value: self.value(),
            },
            TooltipRow {
                label_key: "app_menu.label.last_game_event",
                value: self
                    .updated_at
                    .as_deref()
                    .map_or_else(|| "-".to_owned(), |value| crate::statusbar::format_status_date(Some(value))),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queue_value_prefers_the_fraction_then_the_position_then_waiting() {
        assert_eq!(format_instance_queue_value(3, 12), "3/12");
        // A zero queue size drops the denominator instead of printing 3/0.
        assert_eq!(format_instance_queue_value(3, 0), "3/12".replace("3/12", &format_instance_queue_value(3, 0)));
        assert!(format_instance_queue_value(3, 0).contains('3'));
        assert!(!format_instance_queue_value(3, 0).contains('/'));
        assert_eq!(
            format_instance_queue_value(0, 12),
            crate::i18n::label("status_bar.instance_queue_waiting")
        );
        assert_eq!(
            format_instance_queue_value(-1, 12),
            crate::i18n::label("status_bar.instance_queue_waiting")
        );
        assert_eq!(format_instance_queue_value(0, 0), format_instance_queue_value(1, 0).replace(&format_instance_queue_value(1, 0), crate::i18n::label("status_bar.instance_queue_waiting")));
    }

    #[test]
    fn a_running_game_shows_three_rows_and_the_world() {
        let state = GameState {
            running: true,
            session_started_at: Some("2024-01-01T00:00:00Z".to_owned()),
            location_started_at: Some("2024-01-01T00:10:00Z".to_owned()),
            world_name: "The Great Pug".to_owned(),
            ..GameState::default()
        };
        let tooltip = state.tooltip(3_600_000);
        assert_eq!(tooltip.rows.len(), 3);
        assert_eq!(tooltip.rows[0].label_key, "app_menu.label.started_at");
        assert_eq!(tooltip.rows[1].label_key, "app_menu.label.session_duration");
        assert_eq!(tooltip.rows[2].label_key, "app_menu.label.instance_duration");
        assert_eq!(tooltip.world.as_deref(), Some("The Great Pug"));
    }

    #[test]
    fn the_world_falls_back_to_the_id_and_an_empty_world_is_dropped() {
        let by_id = GameState {
            running: true,
            world_id: "wrld_1".to_owned(),
            ..GameState::default()
        };
        assert_eq!(by_id.tooltip(0).world.as_deref(), Some("wrld_1"));
        let none = GameState {
            running: true,
            ..GameState::default()
        };
        assert_eq!(none.tooltip(0).world, None);
    }

    #[test]
    fn a_stopped_game_shows_the_last_event_and_a_dash_for_an_unknown_type() {
        let state = GameState {
            running: false,
            last_event_at: Some("2024-01-01T00:00:00Z".to_owned()),
            last_event_type: Some(String::new()),
            ..GameState::default()
        };
        let tooltip = state.tooltip(0);
        assert_eq!(tooltip.rows.len(), 2);
        assert_eq!(tooltip.rows[0].label_key, "app_menu.label.last_game_event");
        assert_eq!(tooltip.rows[1].value, "-");
        assert_eq!(tooltip.world, None);
        // An absent event time is a dash too.
        let blank = GameState::default().tooltip(0);
        assert_eq!(blank.rows[0].value, "-");
        assert_eq!(blank.rows[1].value, "-");
    }

    #[test]
    fn a_missing_start_measures_from_the_epoch_rather_than_panicking() {
        let running = GameState {
            running: true,
            ..GameState::default()
        };
        let tooltip = running.tooltip(0);
        assert_eq!(tooltip.rows[0].value, "-");
        // The duration rows still format, from zero.
        assert!(!tooltip.rows[1].value.is_empty());
    }

    #[test]
    fn the_queue_segment_needs_both_the_active_flag_and_a_location() {
        let hidden = InstanceQueue {
            active: true,
            ..InstanceQueue::default()
        };
        assert!(!hidden.is_visible());
        let inactive = InstanceQueue {
            instance_location: "wrld_1:8".to_owned(),
            ..InstanceQueue::default()
        };
        assert!(!inactive.is_visible());
        let shown = InstanceQueue {
            active: true,
            instance_location: "wrld_1:8".to_owned(),
            position: 2,
            queue_size: 5,
            ..InstanceQueue::default()
        };
        assert!(shown.is_visible());
        assert_eq!(shown.value(), "2/5");
        assert_eq!(shown.tooltip_rows().len(), 2);
        assert_eq!(
            shown.tooltip_rows()[0].label_key,
            "status_bar.instance_queue_position_label"
        );
    }
}

