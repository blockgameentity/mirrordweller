//! What VRChat answers about credits, as rows.

use chrono::{DateTime, Local};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Purchase {
    pub name: String,
    pub kind: String,
    pub seller: String,
    pub image: String,
    pub price: i64,
    pub date: String,
    pub ends: String,
    pub gift: bool,
    pub inactive: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Transaction {
    pub name: String,
    /// Shown beside the name, when the name is not the reason itself.
    pub reason: String,
    /// (user id, display name), either of which may be empty.
    pub from: (String, String),
    pub to: (String, String),
    pub date: String,
    pub platform: String,
    pub amount: i64,
    pub balance: Option<i64>,
}

fn text(row: &Value, key: &str) -> String {
    row[key].as_str().unwrap_or_default().to_owned()
}

fn number(row: &Value, key: &str) -> Option<i64> {
    let value = &row[key];
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|n| n.round() as i64))
        .or_else(|| value.as_str()?.parse().ok())
}

fn first(values: &[&str]) -> String {
    values.iter().find(|value| !value.is_empty()).map_or_else(String::new, |v| (*v).to_owned())
}

/// The user's own purchases, newest first.
pub(super) fn purchases(rows: &[Value], me: &str) -> Vec<Purchase> {
    let mut mine: Vec<&Value> =
        rows.iter().filter(|row| row["buyerId"].as_str() == Some(me)).collect();
    let when = |row: &Value| {
        DateTime::parse_from_rfc3339(row["purchaseDate"].as_str().unwrap_or_default())
            .map_or(i64::MIN, |date| date.timestamp_millis())
    };
    mine.sort_by_key(|row| std::cmp::Reverse(when(row)));
    mine.into_iter()
        .map(|row| {
            let kind = text(row, "listingType");
            let image = text(row, "listingImageId");
            Purchase {
                name: first(&[&text(row, "listingDisplayName"), &text(row, "listingId")]),
                seller: text(row, "sellerDisplayName"),
                image: if image.is_empty() {
                    String::new()
                } else {
                    format!("https://api.vrchat.cloud/api/1/file/{image}/1")
                },
                price: number(row, "purchasePrice").unwrap_or(0),
                date: text(row, "purchaseDate"),
                ends: if kind == "permanent" { String::new() } else { text(row, "purchaseEndDate") },
                gift: row["isGift"].as_bool() == Some(true),
                inactive: row["purchaseActive"].as_bool() == Some(false),
                kind,
            }
        })
        .collect()
}

pub(super) fn transactions(body: &Value) -> Vec<Transaction> {
    let rows = body.get("transactions").unwrap_or(body).as_array();
    rows.into_iter()
        .flatten()
        .filter(|row| row.is_object())
        .map(|row| {
            let listing = text(row, "listingDisplayName");
            let reason = text(row, "reasonLabel");
            Transaction {
                name: first(&[&listing, &reason, &text(row, "transactionLineId")]),
                reason: if listing.is_empty() { String::new() } else { reason },
                from: (text(row, "fromUserId"), text(row, "fromUserDisplayName")),
                to: (text(row, "toUserId"), text(row, "toUserDisplayName")),
                date: text(row, "date"),
                platform: text(row, "platform"),
                amount: number(row, "amount").unwrap_or(0),
                balance: number(row, "balance"),
            }
        })
        .collect()
}

/// Credits with their unit: `1,200V`.
pub(super) fn credits(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{grouped}V")
}

pub(super) fn date(stamp: &str) -> String {
    DateTime::parse_from_rfc3339(stamp).map_or_else(
        |_| stamp.to_owned(),
        |date| date.with_timezone(&Local).format("%b %-d, %Y %H:%M").to_string(),
    )
}
