//! The realtime host's global lock order.

use crate::support::{function_body, identifier_end, production_source, rust_sources_below};

#[test]
fn realtime_host_takes_the_friend_owner_lock_before_state() {
    let mut functions_with_both = 0;
    let mut violations = Vec::new();
    for path in rust_sources_below("crates/application-realtime/src/realtime/service/host") {
        let Some(source) = production_source(&path) else {
            continue;
        };
        for (index, _) in source.match_indices("fn ") {
            let name = &source[index + 3..][..identifier_end(&source[index + 3..])];
            let Some(body) = function_body(&source[index..], name) else {
                continue;
            };
            let owner = body.find("lock_friend_owner()");
            let state = body
                .match_indices(".lock()")
                .map(|(position, _)| position)
                .find(|position| body[..*position].trim_end().ends_with("state"));
            if let (Some(owner), Some(state)) = (owner, state) {
                functions_with_both += 1;
                if state < owner {
                    violations.push(format!("{}: {name}", path.display()));
                }
            }
        }
    }
    assert!(
        functions_with_both > 0,
        "lock order scan found no function taking both locks"
    );
    assert!(
        violations.is_empty(),
        "the global lock order is friend owner -> feed owner -> state; these functions take state before the friend owner lock:\n{}",
        violations.join("\n")
    );
}
