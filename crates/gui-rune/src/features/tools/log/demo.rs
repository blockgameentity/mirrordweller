//! Made-up log lines for looking at the page offline.

use std::sync::Arc;

use super::File;
use crate::state::State;
use crate::vrchatlog::{self, Entry};

pub fn demo(s: &mut State) {
    let log = &mut s.features.tools.log;
    log.files = vec![
        File {
            name: "output_log_2026-12-22_18-02-11.txt".into(),
            modified: None,
            size: 4_812_330,
            latest: true,
        },
        File {
            name: "output_log_2026-12-21_20-40-05.txt".into(),
            modified: None,
            size: 912_004,
            latest: false,
        },
    ];
    log.selected_file = log.files[0].name.clone();
    let samples = [
        ("Debug", "Behaviour", "Joining wrld_4432ea9b-729c-46e3-8eaf-846aa0a37fdd:12345~public"),
        ("Debug", "Behaviour", "OnPlayerJoined Mochi (usr_00000000-0000-4000-8000-000000000001)"),
        ("Warning", "Udon", "VM Error: An exception occurred during EXTERN to 'UnityEngineTransform'"),
        ("Error", "AssetBundleDownloadManager", "Unable to load asset bundle: 404 Not Found"),
        ("Debug", "Video Playback", "Attempting to resolve URL 'https://example.com/video.mp4'"),
    ];
    let entries: Vec<Entry> = (0..400)
        .map(|at| {
            let (level, category, message) = samples[at % samples.len()];
            Entry {
                file_name: log.selected_file.clone(),
                line_number: 1000 + at as i64,
                timestamp: format!("2026.12.22 18:{:02}:{:02}", (at / 60) % 60, at % 60),
                level: level.into(),
                category: Some(category.into()),
                message: message.into(),
                raw: None,
                continuation_lines: if level == "Error" {
                    vec!["  at VRC.Core.ApiFile.Download()".into(); 3]
                } else {
                    Vec::new()
                },
            }
        })
        .collect();
    log.total = 12_840;
    log.older = Some(12_440);
    log.entries = Arc::new(entries);
    log.categories = vrchatlog::merge_categories(&[], &log.entries);
    log.level_counts = vec![("Debug".into(), 12_001), ("Warning".into(), 620), ("Error".into(), 219)];
    log.selected = [1397, 1398].into_iter().collect();
}
