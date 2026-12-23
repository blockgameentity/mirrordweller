//! Opening what a pasted text names. Codes are resolved with VRChat first, with
//! the panel still up so a failure leaves the text to fix.

use rune::Tx;
use serde_json::{Value, json};

use super::direct::{self, Target};
use crate::backend::Host;
use crate::entitydialog::Kind;
use crate::features::invites::{self, vrchat_json};
use crate::features::favorites;
use crate::i18n;
use crate::shell;
use crate::state::State;

fn show(s: &mut State, kind: Kind, id: &str, tx: &mut Tx) {
    super::close(s);
    shell::inspect(s, kind, id, "", tx);
}

pub fn direct(s: &mut State, target: Target, tx: &mut Tx) {
    match target {
        Target::World(id) => show(s, Kind::World, &id, tx),
        Target::User(id) => show(s, Kind::User, &id, tx),
        Target::Avatar(id) => show(s, Kind::Avatar, &id, tx),
        Target::Group(id) => show(s, Kind::Group, &id, tx),
        Target::Instance { world, location } => {
            show(s, Kind::World, &world, tx);
            invites::launch(s, &location, tx);
        }
        Target::Collection(id) => {
            super::close(s);
            favorites::import_shared_collection(s, &id, tx);
        }
        Target::ShortName(code) => resolve(s, Code::Instance(code)),
        Target::GroupCode(code) => resolve(s, Code::Group(code)),
    }
}

enum Code {
    Instance(String),
    Group(String),
}

/// What VRChat says an instance code stands for.
fn instance_of(answer: &Value, code: &str) -> Option<Target> {
    let location = answer["location"].as_str().unwrap_or_default();
    let world = answer["world"]["id"].as_str().unwrap_or_default();
    let mut next = direct::parse(location).or_else(|| direct::parse(world))?.target;
    if let Target::Instance { location, .. } = &mut next {
        let short = answer["shortName"].as_str().filter(|it| !it.is_empty()).unwrap_or(code);
        if !location.contains("&shortName=") {
            location.push_str("&shortName=");
            location.push_str(short);
        }
    }
    matches!(next, Target::Instance { .. } | Target::World(_)).then_some(next)
}

/// The group whose `CODE.1234` this is.
fn group_of(answer: &Value, code: &str) -> Option<Target> {
    let text = |group: &Value, key: &str| group[key].as_str().unwrap_or_default().trim().to_owned();
    let found = answer.as_array()?.iter().find(|group| {
        format!("{}.{}", text(group, "shortCode"), text(group, "discriminator")) == code
    })?;
    let id = text(found, "id");
    (!id.is_empty()).then_some(Target::Group(id))
}

async fn ask(host: &Host, code: Code) -> Result<Option<Target>, String> {
    match code {
        Code::Instance(code) => {
            let response = host.vrchat_remote().search_instance_short_name(code.clone()).await;
            Ok(instance_of(&vrchat_json(response)?, &code))
        }
        Code::Group(code) => {
            let params = serde_json::from_value(json!({ "query": code }))
                .map_err(|error| error.to_string())?;
            let response = host.vrchat_remote().search_groups_strict(params).await;
            Ok(group_of(&vrchat_json(response)?, &code))
        }
    }
}

fn resolve(s: &mut State, code: Code) {
    if s.features.command.opening {
        return;
    }
    s.features.command.opening = true;
    let typed = s.features.command.query.text.clone();
    s.backend.call(
        "app__direct_access_resolve",
        move |host| async move { ask(&host, code).await },
        move |s, result, tx| {
            // Closed or retyped since: nobody is waiting for this any more.
            if !s.features.command.opening || s.features.command.query.text != typed {
                return;
            }
            s.features.command.opening = false;
            let failed = i18n::display("prompt.direct_access_omni.description_failed");
            match result {
                Ok(Some(target)) => direct(s, target, tx),
                Ok(None) => s.ui.toasts.error(failed),
                Err(error) => s.ui.toasts.error(format!("{failed} {error}")),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_becomes_its_instance_or_group() {
        let world = "wrld_00000000-0000-4000-8000-000000000001";
        let answer = json!({ "location": format!("{world}:5~region(eu)"), "shortName": "abcd1234" });
        let Some(Target::Instance { location, .. }) = instance_of(&answer, "abcd1234") else {
            panic!("an instance");
        };
        assert_eq!(location, format!("{world}:5~region(eu)&shortName=abcd1234"));
        assert_eq!(
            instance_of(&json!({ "world": { "id": world } }), "x"),
            Some(Target::World(world.into()))
        );
        let groups = json!([{ "id": "grp_1", "shortCode": "ABC", "discriminator": "0001" }]);
        assert_eq!(group_of(&groups, "ABC.0001"), Some(Target::Group("grp_1".into())));
        assert_eq!(group_of(&groups, "ABC.0002"), None);
    }
}
