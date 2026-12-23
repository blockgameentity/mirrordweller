use vrcx_0_application_game::chatbox::{ChatboxConfig, ChatboxFormats, ChatboxProgressStyle};

use super::model::{Heart, Status, PRESETS};
use super::{composer, demo, edit, heart};
use crate::state::State;

fn state() -> State {
    let mut s = State::default();
    demo(&mut s);
    s
}

fn config(s: &State) -> &ChatboxConfig {
    s.features.tools.chatbox.config.as_ref().expect("a config")
}

#[test]
fn editing_saves_once_per_change() {
    let mut s = state();
    edit::commit_host(&mut s);
    assert!(s.backend.calls().is_empty(), "nothing changed, nothing saved");
    edit::set_page(&mut s, "default", |page| page.enabled = false);
    assert!(!config(&s).pages[0].enabled);
    assert_eq!(s.backend.calls(), ["app__chatbox_config_set"]);
}

#[test]
fn number_boxes_clamp_and_fall_back() {
    let mut s = state();
    let key = edit::seconds_key("default");
    s.features.tools.chatbox.drafts.edit(&key).replace_text("9999");
    edit::commit_seconds(&mut s, "default");
    assert_eq!(config(&s).pages[0].seconds, 300);
    s.features.tools.chatbox.drafts.edit(&key).replace_text("soon");
    edit::commit_seconds(&mut s, "default");
    assert_eq!(config(&s).pages[0].seconds, 300);
    assert_eq!(s.features.tools.chatbox.drafts.text(&key), "300");
    s.features.tools.chatbox.drafts.edit("port").replace_text("70000");
    edit::commit_port(&mut s);
    assert_eq!(config(&s).osc_port, 9000);
    assert_eq!(s.features.tools.chatbox.drafts.text("port"), "9000");
}

#[test]
fn lines_and_pages_move_within_bounds() {
    let mut s = state();
    let first = config(&s).pages[0].lines[0].id.clone();
    edit::move_line(&mut s, "default", &first, -1);
    assert_eq!(config(&s).pages[0].lines[0].id, first);
    edit::move_line(&mut s, "default", &first, 1);
    assert_eq!(config(&s).pages[0].lines[1].id, first);
    edit::move_page(&mut s, "demo-system", -1);
    assert_eq!(config(&s).pages[0].id, "demo-system");
}

#[test]
fn presets_keep_the_other_formats() {
    let mut s = state();
    let line = config(&s).pages[0].lines[0].id.clone();
    edit::set_formats(&mut s, "default", &line, |formats| formats.hour12 = true);
    let quotes = PRESETS.iter().find(|preset| preset.id == "music-quotes").expect("preset");
    edit::apply_preset(&mut s, "default", &line, quotes);
    let line = &config(&s).pages[0].lines[0];
    assert_eq!(line.template, "「{title}」\n{progress}");
    assert!(line.formats.hour12);
    assert_eq!(line.formats.progress, ChatboxProgressStyle::Blocks);
    assert!(!quotes.formats(ChatboxFormats::default()).hour12);
}

#[test]
fn leaving_the_page_stops_previewing() {
    let mut s = State::default();
    super::visible(&mut s, true);
    super::visible(&mut s, true);
    super::visible(&mut s, false);
    let calls = s.backend.calls();
    assert_eq!(calls.iter().filter(|name| **name == "app__chatbox_previewing_set").count(), 2);
}

#[test]
fn a_typed_message_stops_at_the_limit() {
    let mut s = state();
    s.features.tools.chatbox.composer.input.replace_text("é".repeat(200));
    composer::changed(&mut s);
    assert_eq!(s.features.tools.chatbox.composer.input.text.chars().count(), 144);
}

#[test]
fn saved_phrases_are_not_repeated() {
    let mut s = state();
    s.features.tools.chatbox.composer.input.replace_text("  brb, getting water ");
    composer::save_phrase(&mut s);
    assert_eq!(config(&s).messages.quick_phrases.len(), 2);
    composer::remove_phrase(&mut s, "brb, getting water");
    assert_eq!(config(&s).messages.quick_phrases.len(), 1);
}

#[test]
fn status_and_heart_read_like_the_web_page() {
    let status = Status {
        activity: "status".into(),
        page_count: 2,
        page_duration_seconds: Some(8),
        page_elapsed_seconds: Some(3),
        ..Status::default()
    };
    assert_eq!(status.label_key(), "view.tools.chatbox.status.showing");
    assert_eq!(status.next_page_in(2), Some(3));
    assert_eq!(status.next_page_in(60), Some(0));
    let waiting = Heart { phase: "waiting".into(), bpm: Some(80), ..Heart::default() };
    assert_eq!(waiting.reading(), None);
    assert_eq!(heart::names(" HR, ,HeartRateInt "), ["HR", "HeartRateInt"]);
}

#[test]
fn boxes_stop_at_their_limit_while_typing() {
    let mut edit = rune::TextEdit::new("é".repeat(70));
    super::edit::cap(&mut edit, 64);
    assert_eq!(edit.text.chars().count(), 64);
    super::edit::cap(&mut edit, 64);
    assert_eq!(edit.text.chars().count(), 64);
}

#[test]
fn a_drop_is_that_many_steps() {
    use super::view_order::steps;
    assert_eq!((steps(0, 2), steps(3, 1), steps(1, 1)), (2, -2, 0));
}
