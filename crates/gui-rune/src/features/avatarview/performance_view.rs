//! The performance tab: one platform's figures against VRChat's limits.

use rune::{El, col, el, row, text};
use rune_kit::{Kit, SegmentedControl, Spinner};

use super::performance::{Analysis, GROUPS, PLATFORMS, Stat, assess, megabytes};
use super::widgets::{fact, heading, note, small, value};
use super::{actions, performance};
use crate::avatarperformance::{Platform, Rank};
use crate::features::avatars::{rank_colour, rank_label};
use crate::i18n;
use crate::state::State;

const RULES: &str = "https://creators.vrchat.com/avatars/avatar-performance-ranking-system/";

pub fn view(s: &State, k: &Kit) -> El {
    let stats = &s.features.avatarview.performance;
    let mut body = col().key("avatar-performance").w_full().gap(12.0);
    let Some((platform, analysis)) = stats.current() else {
        return body.child(note(
            k,
            &i18n::display("dialog.avatar.performance.analysis_unavailable"),
        ));
    };
    if stats.platforms.len() > 1 {
        let present: Vec<(Platform, &str)> = PLATFORMS
            .iter()
            .filter(|(it, _, _)| stats.get(*it).is_some())
            .map(|(it, _, label)| (*it, *label))
            .collect();
        let labels: Vec<String> = present.iter().map(|(_, label)| (*label).to_owned()).collect();
        let at = present.iter().position(|(it, _)| *it == platform);
        body = body.child(
            SegmentedControl::new(&labels, at)
                .fit()
                .on_pick(move |s: &mut State, at, _| {
                    s.features.avatarview.performance.picked = present.get(at).map(|(it, _)| *it);
                })
                .build(k)
                .key("avatar-platform"),
        );
    }
    let json = match analysis {
        Analysis::Ready(json) => json,
        Analysis::Loading => {
            let words = i18n::display("dialog.avatar.performance.analysis_loading");
            return body.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(Spinner::new().build(k))
                    .child(value(k, &words)),
            );
        }
        other => {
            let words = i18n::display(if *other == Analysis::Pending {
                "dialog.avatar.performance.analysis_pending"
            } else {
                "dialog.avatar.performance.analysis_unavailable"
            });
            let again = small(
                k,
                "avatar-analysis-again",
                i18n::display("common.actions.refresh"),
                |s, _| performance::load(s),
            );
            return body.child(note(k, &words)).child(row().child(again));
        }
    };
    let rating = json
        .get("performanceRating")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let (rules, anchor) = if platform == Platform::Pc {
        ("dialog.avatar.performance.pc_rules", "#pc-limits")
    } else {
        ("dialog.avatar.performance.mobile_rules", "#mobile-limits")
    };
    body = body.child(
        row()
            .w_full()
            .flex_wrap()
            .gap(8.0)
            .items_center()
            .child(text(rank_label(rating)).font(k.ty.body_medium).color(rank_colour(k, rating)))
            .child(small(k, "avatar-rules", i18n::display(rules), move |s, tx| {
                actions::open_url(s, tx, &format!("{RULES}{anchor}"));
            })),
    );
    let figures = json.get("avatarStats").cloned().unwrap_or_default();
    let mut facts = col().w_full().gap(4.0);
    let texture = assess(platform, "totalTextureUsage", &figures).map(|stat| {
        let limit = stat.limit.map(|max| format!(" / {max}")).unwrap_or_default();
        format!("{}{limit} {}", stat.value, crate::bytes::megabyte())
    });
    let triangles = assess(platform, "totalPolygons", &figures).map(|stat| stat.value);
    for (label, words) in [
        ("download_size", megabytes(json, "fileSize")),
        ("texture_memory", texture),
        ("uncompressed_size", megabytes(json, "uncompressedSize")),
        ("stat.triangles", triangles),
    ] {
        if let Some(words) = words {
            let label = i18n::display(&format!("dialog.avatar.performance.{label}"));
            facts = facts.child(fact(k, &label, value(k, &words)));
        }
    }
    body = body.child(facts);
    for (group, entries) in GROUPS {
        let lines: Vec<El> = entries
            .iter()
            .filter_map(|(key, label)| {
                Some(line(k, label, &assess(platform, key, &figures)?))
            })
            .collect();
        if lines.is_empty() {
            continue;
        }
        body = body.child(
            col()
                .w_full()
                .gap(8.0)
                .child(heading(
                    k,
                    &i18n::display(&format!("dialog.avatar.performance.group.{group}")),
                ))
                .children(lines),
        );
    }
    body
}

fn line(k: &Kit, label: &str, stat: &Stat) -> El {
    let colour = stat
        .rank
        .map_or(k.c.text_base, |rank| rank_colour(k, rank.name()));
    let shown = match &stat.limit {
        Some(limit) => format!("{} / {limit}", stat.value),
        None => stat.value.clone(),
    };
    let mut top = row().w_full().gap(8.0).child(
        text(i18n::display(&format!("dialog.avatar.performance.stat.{label}")))
            .font(k.ty.small)
            .color(k.c.text_muted)
            .truncate()
            .grow(1.0)
            .min_w(0.0),
    );
    if let Some(rank @ (Rank::Poor | Rank::VeryPoor)) = stat.rank {
        top = top.child(text(rank_label(rank.name())).font(k.ty.small).color(colour));
    }
    top = top.child(text(shown).font(k.ty.small).color(colour));
    let mut block = col().w_full().gap(2.0).child(top);
    if let Some(ratio) = stat.ratio {
        let share = ratio.clamp(0.0, 1.0);
        block = block.child(
            row()
                .w_full()
                .h(3.0)
                .radius(1.5)
                .fill(k.c.surface_raised)
                .child(el().h(3.0).radius(1.5).fill(colour).grow(share).w(0.0))
                .child(el().h(3.0).grow(1.0 - share).w(0.0)),
        );
    }
    block
}
