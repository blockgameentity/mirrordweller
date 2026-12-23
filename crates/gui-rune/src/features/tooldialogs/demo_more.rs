//! Made-up data for the automation and purchase dialogs.

use serde_json::json;

use super::{presence, presence_model as rules, purchases, purchases_model, reply};
use crate::state::State;
use crate::store::Load;

pub(super) fn fill(s: &mut State, tool: &str, mode: &str) {
    let friends: Vec<String> =
        s.store.roster.by_name().iter().take(3).map(|friend| friend.id.clone()).collect();
    let data = &mut s.features.tooldialogs;

    let time = tool != "presence-room-rules";
    let mut first = if time {
        rules::new_time_rule("Asleep", 1, 1)
    } else {
        rules::new_context_rule("Open house", 1, 1)
    };
    rules::set_action(&mut first, "status", Some("busy".to_owned()));
    rules::set_action(&mut first, "statusDescription", Some("zzz".to_owned()));
    let mut second = if time {
        rules::new_time_rule("Weekend evenings", 2, 2)
    } else {
        rules::new_context_rule("With friends", 2, 2)
    };
    second["enabled"] = false.into();
    if !time {
        first["preset"] = "withSelectedFriend".into();
        first["specificFriendIds"] = json!(friends);
        rules::rebuild(&mut first);
    }
    data.presence = presence::Presence::default();
    data.presence.time = time;
    data.presence.load = Load::Ready;
    data.presence.rules = vec![first, second];
    data.presence.select("");

    data.reply.load = Load::Ready;
    data.reply.values = reply::Settings {
        mode: reply::SELECTED.to_owned(),
        groups: vec!["group_0".to_owned()],
        statuses: vec!["join me".to_owned(), "active".to_owned()],
        slot: "1".to_owned(),
    };
    data.reply.messages = vec![(0, "On my way".to_owned()), (1, "Come on over!".to_owned())];

    let me = s.store.me().to_owned();
    let buys = [
        json!({ "buyerId": me, "listingDisplayName": "Supporter badge", "listingType": "permanent",
                "sellerDisplayName": "Cat Cafe", "purchasePrice": 1200,
                "purchaseDate": "2026-11-02T18:20:00Z", "purchaseActive": true }),
        json!({ "buyerId": me, "listingDisplayName": "VIP room, one month", "listingType": "subscription",
                "sellerDisplayName": "Night Club", "purchasePrice": 400, "isGift": true,
                "purchaseDate": "2026-09-14T09:00:00Z", "purchaseEndDate": "2026-10-14T09:00:00Z",
                "purchaseActive": false }),
    ];
    let moves = json!([
        { "listingDisplayName": "Supporter badge", "reasonLabel": "Purchase",
          "toUserDisplayName": "Cat Cafe", "date": "2026-11-02T18:20:00Z",
          "platform": "standalonewindows", "amount": -1200, "balance": 3800 },
        { "reasonLabel": "Credit pack", "date": "2026-11-01T10:00:00Z", "amount": 5000,
          "balance": 5000 },
    ]);
    s.features.tooldialogs.purchases = purchases::History {
        load: Load::Ready,
        purchases: purchases_model::purchases(&buys, &me),
        transactions_load: Load::Ready,
        transactions: purchases_model::transactions(&moves),
        show_transactions: mode == "transactions",
        ..purchases::History::default()
    };
}
