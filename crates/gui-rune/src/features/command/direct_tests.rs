use super::*;

const WORLD: &str = "wrld_00000000-0000-4000-8000-000000000001";
const AVATAR: &str = "avtr_00000000-0000-4000-8000-000000000001";

fn target(input: &str) -> Option<Target> {
    parse(input).map(|found| found.target)
}

fn instance(short: &str) -> Target {
    let suffix = if short.is_empty() { String::new() } else { format!("&shortName={short}") };
    Target::Instance { world: WORLD.into(), location: format!("{WORLD}:123~region(eu){suffix}") }
}

#[test]
fn ids_open_their_kind() {
    assert_eq!(target(" usr_abc "), Some(Target::User("usr_abc".into())));
    assert_eq!(target(WORLD), Some(Target::World(WORLD.into())));
    assert_eq!(target(AVATAR), Some(Target::Avatar(AVATAR.into())));
    assert_eq!(target("grp_abc"), Some(Target::Group("grp_abc".into())));
    assert_eq!(target("VRCHAT.1234"), Some(Target::GroupCode("VRCHAT.1234".into())));
}

#[test]
fn instance_tags_and_links_can_be_launched() {
    assert_eq!(target(&format!("{WORLD}:123~region(eu)")), Some(instance("")));
    assert_eq!(
        target(&format!("{WORLD}&instanceId=123~region(eu)")),
        Some(instance(""))
    );
    let launch = format!(
        "https://vrchat.com/home/launch?worldId={WORLD}&instanceId=123~region(eu)&shortName=abcd1234"
    );
    assert_eq!(target(&launch), Some(instance("abcd1234")));
    let relay = format!("https://open.vrcx-0.dev/instance/{WORLD}?instanceId=123~region(eu)");
    assert_eq!(target(&relay), Some(instance("")));
    let vrchat = format!("vrchat://launch?ref=vrchat.com&id={WORLD}:123~region(eu)");
    assert_eq!(target(&vrchat), Some(instance("")));
}

#[test]
fn web_and_share_addresses_open_their_page() {
    let page = format!("/home/world/{WORLD}");
    assert_eq!(target(&page), Some(Target::World(WORLD.into())));
    assert_eq!(
        target("https://vrchat.com/home/user/usr_1"),
        Some(Target::User("usr_1".into()))
    );
    assert_eq!(
        target(&format!("https://open.vrcx-0.dev/avatar/{AVATAR}")),
        Some(Target::Avatar(AVATAR.into()))
    );
    assert_eq!(target("https://vrch.at/abcd1234"), Some(Target::ShortName("abcd1234".into())));
    assert_eq!(target("https://vrc.group/ABC.0001"), Some(Target::GroupCode("ABC.0001".into())));
}

#[test]
fn a_bare_word_is_only_a_guess() {
    assert_eq!(parse("a1b2c3d4").map(|f| f.sure), Some(false));
    assert_eq!(parse("Midnight"), None);
    assert_eq!(parse("aB3defghij").map(|f| f.sure), Some(false));
    assert_eq!(parse("kestrel"), None);
    assert_eq!(parse("great pug"), None);
    assert_eq!(parse(""), None);
}
