use super::adapter::{self, VersionRule};
use super::invite::Invite;
use crate::dvr_mod_install::Family;
use crate::dvr_mod_recipes as book;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Have {
    pub id: String,
    pub version: String,
    pub off: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Here {
    pub game: Option<String>,
    pub family: Option<Family>,
    pub mods: Vec<Have>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum What {
    GameBuild,
    NoMods,
    NoPortSupport,
    NotInCatalog,
    Missing,
    Off,
    Older,
    HostOlder,
    Protocol,
    HostProtocol,
    OtherOnline,
    Unverified,
    RemovesOthers,
    FamilyDiffers,
    BuildsFollow,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fix {
    Install,
    Update,
    TurnOn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Item {
    pub id: String,
    pub what: What,
    pub mine: String,
    pub theirs: String,
    pub required: bool,
    pub blocks: bool,
    pub fix: Option<Fix>,
}

impl Item {
    fn new(id: &str, what: What) -> Item {
        Item {
            id: id.to_owned(),
            what,
            mine: String::new(),
            theirs: String::new(),
            required: true,
            blocks: false,
            fix: None,
        }
    }

    fn versions(mut self, mine: &str, theirs: &str) -> Item {
        self.mine = mine.to_owned();
        self.theirs = theirs.to_owned();
        self
    }

    fn blocking(mut self) -> Item {
        self.blocks = true;
        self
    }

    fn fixed_by(mut self, fix: Fix) -> Item {
        self.fix = Some(fix);
        self
    }

    fn optional(mut self) -> Item {
        self.required = false;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Report {
    pub items: Vec<Item>,
    pub blocked: bool,
    pub ready: bool,
}

fn compare_versions(rule: VersionRule, id: &str, mine: &str, theirs: &str) -> Option<Item> {
    if mine.is_empty() || theirs.is_empty() || mine.eq_ignore_ascii_case(theirs) {
        return None;
    }
    if book::newer(theirs, mine) {
        return Some(
            Item::new(id, What::Older)
                .versions(mine, theirs)
                .fixed_by(Fix::Update),
        );
    }
    match rule {
        VersionRule::AtLeast => None,
        _ => Some(Item::new(id, What::HostOlder).versions(mine, theirs)),
    }
}

pub(crate) fn check(invite: &Invite, skipped: &[String], here: &Here) -> Report {
    let mut items = Vec::new();
    let Some(adapter) = adapter::by_id(invite.game_mod) else {
        return Report {
            items: vec![Item::new(invite.game_mod, What::Unknown).blocking()],
            blocked: true,
            ready: false,
        };
    };
    if let Some(game) = here.game.as_deref() {
        if !invite.game.is_empty() && game != invite.game {
            items.push(
                Item::new("game", What::GameBuild)
                    .versions(game, &invite.game)
                    .blocking(),
            );
        }
    }
    let Some(family) = here.family else {
        items.push(Item::new(adapter.id, What::NoMods).blocking());
        return finish(items);
    };
    let fam_name = invite_family(family);
    if !invite.family.is_empty() && invite.family != fam_name {
        items.push(
            Item::new("port", What::FamilyDiffers)
                .versions(fam_name, &invite.family)
                .optional(),
        );
    }
    let have = |id: &str| here.mods.iter().find(|m| m.id == id);
    for other in adapter::ADAPTERS.iter().filter(|a| a.id != adapter.id) {
        if have(other.id).is_some_and(|m| !m.off) {
            items.push(Item::new(other.id, What::OtherOnline).optional());
        }
    }
    if !adapter.verified_on(family) {
        items.push(Item::new(adapter.id, What::Unverified).optional());
    }
    if adapter.warning == "removes_others" {
        items.push(Item::new(adapter.id, What::RemovesOthers).optional());
    }
    if adapter.in_catalog() && !adapter.installable_on(family) {
        items.push(Item::new(adapter.id, What::NoPortSupport).blocking());
    } else if !adapter.can_be_installed() && have(adapter.id).is_none() {
        items.push(Item::new(adapter.id, What::NotInCatalog).blocking());
    }
    let theirs = invite.version.as_str();
    match have(adapter.id) {
        None if adapter.can_be_installed() && adapter.installable_on(family) => {
            items.push(
                Item::new(adapter.id, What::Missing)
                    .versions("", theirs)
                    .fixed_by(Fix::Install),
            );
        }
        None => {}
        Some(m) => {
            if m.off {
                items.push(Item::new(adapter.id, What::Off).fixed_by(Fix::TurnOn));
            }
            if adapter.version == VersionRule::Protocol {
                let mine_p = adapter.protocol_of(&m.version);
                let theirs_p = if invite.protocol.is_empty() {
                    adapter.protocol_of(theirs)
                } else {
                    invite.protocol.clone()
                };
                if !mine_p.is_empty() && !theirs_p.is_empty() && mine_p != theirs_p {
                    if book::newer(&theirs_p, &mine_p) {
                        items.push(
                            Item::new(adapter.id, What::Protocol)
                                .versions(&mine_p, &theirs_p)
                                .fixed_by(Fix::Update),
                        );
                    } else {
                        items.push(
                            Item::new(adapter.id, What::HostProtocol)
                                .versions(&mine_p, &theirs_p)
                                .blocking(),
                        );
                    }
                } else if !theirs.is_empty() && !m.version.is_empty() && m.version != theirs {
                    items.push(
                        Item::new(adapter.id, What::BuildsFollow)
                            .versions(&m.version, theirs)
                            .optional(),
                    );
                }
            } else if let Some(item) =
                compare_versions(adapter.version, adapter.id, &m.version, theirs)
            {
                items.push(item);
            }
            for (id, min) in adapter.needs {
                match have(id) {
                    None => items.push(
                        Item::new(id, What::Missing)
                            .versions("", min)
                            .fixed_by(Fix::Install),
                    ),
                    Some(need) if book::at_least(&need.version, min) == Some(false) => items.push(
                        Item::new(id, What::Older)
                            .versions(&need.version, min)
                            .fixed_by(Fix::Update),
                    ),
                    Some(_) => {}
                }
            }
        }
    }
    for (id, version) in &invite.mods {
        if id == adapter.id || adapter::by_id(id).is_some() {
            continue;
        }
        let Some(recipe) = book::recipe(id) else {
            continue;
        };
        match have(id) {
            None if recipe.plan_for(family).is_none() => {
                items.push(Item::new(id, What::NoPortSupport).optional());
            }
            None => items.push(
                Item::new(id, What::Missing)
                    .versions("", version)
                    .fixed_by(Fix::Install)
                    .optional(),
            ),
            Some(m) => {
                if m.off {
                    items.push(Item::new(id, What::Off).fixed_by(Fix::TurnOn).optional());
                }
                if let Some(item) = compare_versions(VersionRule::AtLeast, id, &m.version, version)
                {
                    items.push(item.optional());
                }
            }
        }
    }
    for id in skipped {
        items.push(Item::new(id, What::Unknown).optional());
    }
    finish(items)
}

fn finish(items: Vec<Item>) -> Report {
    let blocked = items.iter().any(|i| i.blocks);
    let ready = !blocked && !items.iter().any(|i| i.required && i.fix.is_some());
    Report {
        items,
        blocked,
        ready,
    }
}

pub(crate) fn invite_family(family: Family) -> &'static str {
    match family {
        Family::Larp => "larp",
        Family::Vodka => "vodka",
        Family::Mandy => "mandy",
        Family::Victory => "victory",
        Family::Darner => "darner",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::invite::Token;

    fn invite(game_mod: &'static str, version: &str, token: Token) -> Invite {
        Invite {
            game_mod,
            protocol: adapter::by_id(game_mod).unwrap().protocol_of(version),
            version: version.into(),
            token,
            game: "1.0.2.1".into(),
            family: "larp".into(),
            host: "Host".into(),
            mods: vec![("vise".into(), "0.6.2".into())],
        }
    }

    fn lobby() -> Token {
        Token::Lobby {
            code: "ABC234".into(),
        }
    }

    fn here(mods: &[(&str, &str, bool)]) -> Here {
        Here {
            game: Some("1.0.2.1".into()),
            family: Some(Family::Larp),
            mods: mods
                .iter()
                .map(|(id, v, off)| Have {
                    id: (*id).into(),
                    version: (*v).into(),
                    off: *off,
                })
                .collect(),
        }
    }

    fn whats(report: &Report) -> Vec<(String, What, Option<Fix>, bool)> {
        report
            .items
            .iter()
            .map(|i| (i.id.clone(), i.what, i.fix, i.required))
            .collect()
    }

    #[test]
    fn a_fresh_port_gets_the_online_mod_and_may_take_the_hosts_other_mods() {
        let report = check(&invite("keroseneMulti", "1.2.0", lobby()), &[], &here(&[]));
        assert_eq!(
            whats(&report),
            [
                ("keroseneMulti".into(), What::Unverified, None, false),
                (
                    "keroseneMulti".into(),
                    What::Missing,
                    Some(Fix::Install),
                    true
                ),
                ("vise".into(), What::Missing, Some(Fix::Install), false),
            ]
        );
        assert!(!report.ready && !report.blocked);
        let done = check(
            &invite("keroseneMulti", "1.2.0", lobby()),
            &[],
            &here(&[
                ("keroseneMulti", "1.2.0", false),
                ("kerosene", "0.13.0", false),
            ]),
        );
        assert!(done.ready, "{:?}", done.items);
    }

    #[test]
    fn versions_follow_each_mods_rule() {
        let older = check(
            &invite("keroseneMulti", "1.2.0", lobby()),
            &[],
            &here(&[
                ("keroseneMulti", "1.1.1", true),
                ("vise", "0.6.2", false),
                ("kerosene", "0.9.0", false),
            ]),
        );
        assert_eq!(
            whats(&older),
            [
                ("keroseneMulti".into(), What::Unverified, None, false),
                ("keroseneMulti".into(), What::Off, Some(Fix::TurnOn), true),
                ("keroseneMulti".into(), What::Older, Some(Fix::Update), true),
                ("kerosene".into(), What::Older, Some(Fix::Update), true),
            ]
        );
        let newer_here = check(
            &invite("keroseneMulti", "1.1.1", lobby()),
            &[],
            &here(&[
                ("keroseneMulti", "1.2.0", false),
                ("vise", "0.6.2", false),
                ("kerosene", "0.13.0", false),
            ]),
        );
        assert!(newer_here.ready);
        assert_eq!(whats(&newer_here).len(), 1);
        let code = Token::InviteCode {
            code: "sixm-0a1b-2c3d-4e5f".into(),
        };
        let same_protocol = check(
            &invite("sixm", "p11.199", code.clone()),
            &[],
            &here(&[("sixm", "p11.197", false), ("vise", "0.6.2", false)]),
        );
        assert_eq!(
            whats(&same_protocol),
            [("sixm".into(), What::BuildsFollow, None, false)]
        );
        assert!(same_protocol.ready);
        let behind = check(
            &invite("sixm", "p12.1", code.clone()),
            &[],
            &here(&[("sixm", "p11.199", false)]),
        );
        assert_eq!(behind.items[0].what, What::Protocol);
        assert_eq!(behind.items[0].fix, Some(Fix::Update));
        let ahead = check(
            &invite("sixm", "p10.150", code),
            &[],
            &here(&[("sixm", "p11.199", false)]),
        );
        assert_eq!(ahead.items[0].what, What::HostProtocol);
        assert!(ahead.blocked);
    }

    #[test]
    fn another_online_mod_the_game_build_and_the_port_are_named() {
        let mut mine = here(&[("sixm", "p11.199", false), ("vise", "0.6.2", false)]);
        mine.game = Some("1.0.2.0".into());
        mine.family = Some(Family::Vodka);
        let report = check(
            &invite("keroseneMulti", "1.2.0", lobby()),
            &["madeUp".into()],
            &mine,
        );
        let list = whats(&report);
        assert_eq!(list[0], ("game".into(), What::GameBuild, None, true));
        assert_eq!(list[1], ("port".into(), What::FamilyDiffers, None, false));
        assert_eq!(list[2], ("sixm".into(), What::OtherOnline, None, false));
        assert!(list.contains(&("keroseneMulti".into(), What::Unverified, None, false)));
        assert!(list.contains(&("madeUp".into(), What::Unknown, None, false)));
        assert!(report.blocked);
        let no_mods = check(
            &invite("keroseneMulti", "1.2.0", lobby()),
            &[],
            &Here {
                family: None,
                ..Here::default()
            },
        );
        assert!(no_mods.blocked);
        assert_eq!(no_mods.items[0].what, What::NoMods);
    }

    #[test]
    fn a_mod_the_port_cannot_load_blocks() {
        let mut victory = here(&[]);
        victory.family = Some(Family::Victory);
        let report = check(
            &invite(
                "sixm",
                "p11.199",
                Token::InviteCode {
                    code: "sixm-0a1b-2c3d-4e5f".into(),
                },
            ),
            &[],
            &victory,
        );
        assert!(report.blocked);
        assert!(report
            .items
            .iter()
            .any(|i| i.id == "sixm" && i.what == What::NoPortSupport));
        victory.family = Some(Family::Vodka);
        let code = Token::InviteCode {
            code: "sixm-0a1b-2c3d-4e5f".into(),
        };
        let back = check(&invite("sixm", "p11.199", code), &[], &victory);
        assert!(!back.blocked);
        assert!(back
            .items
            .iter()
            .any(|i| i.id == "sixm" && i.what == What::Missing && i.fix == Some(Fix::Install)));
        assert!(back
            .items
            .iter()
            .all(|i| i.id != "sixm" || i.what != What::NotInCatalog));
    }
}
