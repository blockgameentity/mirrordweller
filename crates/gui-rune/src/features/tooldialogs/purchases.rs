//! Purchase history: what was bought, and how the credit balance moved.

use serde_json::Value;

use super::purchases_model::{self as model, Purchase, Transaction};
use crate::state::State;
use crate::store::Load;

const PURCHASE_PAGE: i32 = 50;
const MAX_PAGES: i32 = 40;
const TRANSACTIONS: i32 = 100;

#[derive(Debug, Clone, Default)]
pub(super) struct History {
    pub load: Load,
    pub purchases: Vec<Purchase>,
    /// Idle until the tab is first shown.
    pub transactions_load: Load,
    pub transactions: Vec<Transaction>,
    pub show_transactions: bool,
    /// The listing type shown, or all of them when empty.
    pub kind: String,
    pub generation: u64,
}

impl History {
    /// The listing types bought, in the order first seen.
    pub(super) fn kinds(&self) -> Vec<String> {
        let mut kinds: Vec<String> = Vec::new();
        for purchase in &self.purchases {
            if !purchase.kind.is_empty() && !kinds.contains(&purchase.kind) {
                kinds.push(purchase.kind.clone());
            }
        }
        kinds
    }

    pub(super) fn shown(&self) -> impl Iterator<Item = &Purchase> {
        self.purchases.iter().filter(|row| self.kind.is_empty() || row.kind == self.kind)
    }
}

fn body(status: i32, data: &str) -> Result<Value, String> {
    let json: Value = serde_json::from_str(data).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(json);
    }
    Err(json
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map_or_else(|| format!("VRChat answered with status {status}"), str::to_owned))
}

pub(super) fn load(s: &mut State) {
    let generation = s.features.tooldialogs.purchases.generation + 1;
    s.features.tooldialogs.purchases = History { generation, ..History::default() };
    load_purchases(s);
}

/// Reloads the tab in view.
pub(super) fn refresh(s: &mut State) {
    if s.features.tooldialogs.purchases.show_transactions {
        load_transactions(s);
    } else {
        load_purchases(s);
    }
}

pub(super) fn show(s: &mut State, transactions: bool) {
    let data = &mut s.features.tooldialogs.purchases;
    data.show_transactions = transactions;
    if transactions && matches!(data.transactions_load, Load::Idle) {
        load_transactions(s);
    }
}

fn load_purchases(s: &mut State) {
    let me = s.store.me().to_owned();
    let data = &mut s.features.tooldialogs.purchases;
    data.load = Load::Loading;
    let generation = data.generation;
    let buyer = me.clone();
    s.backend.call(
        "app__vrchat_economy_purchases_get",
        move |host| async move {
            let mut rows = Vec::new();
            for page in 0..MAX_PAGES {
                let response = host
                    .vrchat_remote()
                    .economy_purchases(buyer.clone(), PURCHASE_PAGE, page * PURCHASE_PAGE)
                    .await
                    .map_err(|error| error.to_string())?;
                let page = body(response.status, &response.data)?;
                let page = page.as_array().cloned().unwrap_or_default();
                let full = page.len() == PURCHASE_PAGE as usize;
                rows.extend(page);
                if !full {
                    break;
                }
            }
            Ok::<_, String>(rows)
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.purchases;
            if data.generation != generation {
                return;
            }
            match result {
                Ok(rows) => {
                    data.purchases = model::purchases(&rows, &me);
                    if !data.kind.is_empty() && !data.kinds().contains(&data.kind) {
                        data.kind.clear();
                    }
                    data.load = Load::Ready;
                }
                Err(error) => data.load = Load::Failed(error),
            }
        },
    );
}

fn load_transactions(s: &mut State) {
    let me = s.store.me().to_owned();
    let data = &mut s.features.tooldialogs.purchases;
    data.transactions_load = Load::Loading;
    let generation = data.generation;
    s.backend.call(
        "app__vrchat_economy_transactions_get",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .economy_transactions(me, TRANSACTIONS)
                .await
                .map_err(|error| error.to_string())?;
            body(response.status, &response.data)
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.purchases;
            if data.generation != generation {
                return;
            }
            match result {
                Ok(json) => {
                    data.transactions = model::transactions(&json);
                    data.transactions_load = Load::Ready;
                }
                Err(error) => data.transactions_load = Load::Failed(error),
            }
        },
    );
}
