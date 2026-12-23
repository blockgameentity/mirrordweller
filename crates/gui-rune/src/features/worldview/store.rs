//! What the world sells, read only, with what I already own marked.

use std::collections::BTreeSet;

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Badge, Kit, Spinner};
use serde_json::Value;

use super::model::answer;
use super::widgets::{note, small};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Store {
    pub load: Load,
    pub listings: Vec<Value>,
    pub owned: BTreeSet<String>,
}

const PAGE: i32 = 50;

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn ensure(s: &mut State) {
    if s.features.worldview.store.load == Load::Idle {
        reload(s);
    }
}

fn reload(s: &mut State) {
    let wv = &mut s.features.worldview;
    let Some(store) = wv.world.as_ref().map(|world| world.store_id.clone()).filter(|id| !id.is_empty()) else {
        return;
    };
    wv.store.load = Load::Loading;
    let generation = wv.generation;
    s.backend.call(
        "app__vrchat_economy_store_get",
        move |host| async move { host.vrchat_remote().economy_store(store).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            match result.and_then(|r| answer(r.status, &r.data)) {
                Ok(body) => {
                    let listings = body["listings"].as_array().cloned().unwrap_or_default();
                    let any = !listings.is_empty();
                    s.features.worldview.store.listings = listings;
                    s.features.worldview.store.load = Load::Ready;
                    if any {
                        purchases(s, 0);
                    }
                }
                Err(error) => s.features.worldview.store.load = Load::Failed(error),
            }
        },
    );
}

fn purchases(s: &mut State, offset: i32) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let generation = s.features.worldview.generation;
    let buyer = me.clone();
    s.backend.call(
        "app__vrchat_economy_purchases_get",
        move |host| async move { host.vrchat_remote().economy_purchases(buyer, PAGE, offset).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            // Without the purchases nothing is marked; the listings still show.
            let Ok(body) = result.and_then(|r| answer(r.status, &r.data)) else {
                return;
            };
            let rows = body["purchases"].as_array().or_else(|| body.as_array()).cloned().unwrap_or_default();
            s.features.worldview.store.owned.extend(owned(&rows, &me));
            if rows.len() >= PAGE as usize && offset < 2000 {
                purchases(s, offset + PAGE);
            }
        },
    );
}

/// The listing and product ids of `me`'s purchases still in force.
fn owned(purchases: &[Value], me: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mine = purchases
        .iter()
        .filter(|it| it["purchaseActive"].as_bool() == Some(true) && str_of(it, "buyerId") == me);
    for purchase in mine {
        ids.push(str_of(purchase, "listingId").to_owned());
        for product in purchase["products"].as_array().into_iter().flatten() {
            ids.push(str_of(product, "id").to_owned());
        }
    }
    ids.retain(|id| !id.is_empty());
    ids
}

fn price(listing: &Value) -> String {
    let price = listing["priceTokens"].as_u64().unwrap_or(0);
    if price == 0 {
        return i18n::display("economy.free");
    }
    let mut label = format!("{price}V");
    if let Some(plus) = listing["vrcPlusDiscountPrice"].as_u64().filter(|plus| *plus != price) {
        let plus = i18n::display_with("economy.vrc_plus_price", &[("price", &format!("{plus}V"))]);
        label = format!("{label} · {plus}");
    }
    label
}

fn term(listing: &Value) -> String {
    let duration = listing["duration"].as_u64().unwrap_or(0);
    let kind = str_of(listing, "durationType");
    if duration > 0 && !kind.is_empty() {
        let unit = kind.to_lowercase().trim_end_matches('s').to_owned();
        let length = if ["day", "week", "month", "year"].contains(&unit.as_str()) {
            let form = if duration == 1 { "one" } else { "other" };
            i18n::display_with(&format!("economy.duration.{unit}_{form}"), &[("count", &duration.to_string())])
        } else {
            format!("{duration} {kind}")
        };
        return i18n::display_with("economy.subscription_term", &[("duration", &length)]);
    }
    match str_of(listing, "listingType") {
        "" | "permanent" => i18n::display("economy.permanent"),
        other => other.to_owned(),
    }
}

fn image_url(listing: &Value) -> String {
    match (str_of(listing, "imageUrl"), str_of(listing, "imageId")) {
        ("", "") => String::new(),
        ("", id) => format!("https://api.vrchat.cloud/api/1/file/{id}/1"),
        (url, _) => url.to_owned(),
    }
}

fn card(s: &State, k: &Kit, at: usize, listing: &Value) -> El {
    let store = &s.features.worldview.store;
    let id = [str_of(listing, "listingId"), str_of(listing, "id")].into_iter().find(|id| !id.is_empty());
    let id = id.unwrap_or_default();
    let owned = store.owned.contains(id)
        || listing["productIds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|product| store.owned.contains(product));
    let name = match str_of(listing, "displayName") {
        "" => id,
        name => name,
    };
    let mut words = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(name.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).wrap())
        .child(note(k, &term(listing)));
    if !str_of(listing, "description").is_empty() {
        words = words.child(note(k, str_of(listing, "description")));
    }
    words = words.child(note(k, &price(listing)));
    if owned {
        words = words.child(row().child(Badge::new(i18n::display("economy.owned")).build(k)));
    }
    let mut picture = el().size(56.0, 56.0).clip_rounded(8.0).fill(k.c.surface_raised);
    if let Some(pixels) = s.ui.images.get(&s.backend, &image_url(listing), 56.0) {
        picture = picture.child(el().size(56.0, 56.0).pixels_fit(&pixels, SurfaceFit::Fill));
    }
    row().key(format!("listing-{at}")).w_full().py(8.0).gap(8.0).items_start().child(picture).child(words)
}

pub fn view(s: &State, k: &Kit) -> El {
    let store = &s.features.worldview.store;
    let mut body = col()
        .key("world-store")
        .w_full()
        .gap(4.0)
        .child(note(k, &i18n::display("economy.store_read_only_hint")))
        .child(row().ml(-10.0).child(small(k, "world-store-refresh", i18n::display("common.actions.refresh"), |s, _| reload(s))));
    body = match &store.load {
        Load::Idle | Load::Loading => body.child(Spinner::new().build(k)),
        Load::Failed(error) => {
            body.child(note(k, &i18n::display("economy.store_failed_to_load"))).child(note(k, error))
        }
        Load::Ready if store.listings.is_empty() => body.child(note(k, &i18n::display("economy.store_empty"))),
        Load::Ready => body.children(store.listings.iter().enumerate().map(|(at, it)| card(s, k, at, it))),
    };
    body
}
