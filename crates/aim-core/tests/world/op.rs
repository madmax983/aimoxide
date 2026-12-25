//! What can happen in the world.

use aim_core::{Edit, GroupName, Privacy, Profile, ScreenName, TypingState};
use proptest::prelude::*;

use crate::model::PEOPLE;

/// One of the names below that belongs to the bot, and one to nobody.
pub(crate) const NAMES: [&str; 7] = [
    "Ann Lee",
    "Bob",
    "Cat Nap",
    "Dee Dee",
    "Eve",
    "SmarterCrab",
    "Nobody Here",
];
const GROUPS: [&str; 4] = ["Buddies", "Family", "Co-Workers", "Band"];

/// How a client comes back.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Return {
    /// The same page, which still knows everything.
    Resumed,
    /// The page was loaded again, and remembers how far it was.
    Reloaded,
    /// A page that knows nothing.
    Fresh,
}

#[derive(Clone, Debug)]
pub(crate) enum Op {
    SignOn(usize),
    SignOff(usize),
    Kick(usize),
    /// A stream connects.
    Attach(usize, Return),
    /// A stream gets some of its events to the client and then dies, sure
    /// only of some of those.
    Die(usize, usize, usize),
    CatchUp(usize),
    Im(usize, usize),
    Typing(usize, usize, TypingState),
    Away(usize, Option<u8>),
    Idle(usize, Option<u64>),
    Warn(usize, usize, bool),
    Edit(usize, Edit),
    BotReplies(usize),
    Broadcast,
    Wait(u64),
}

/// Lowercase and without spaces: another spelling of the same name.
pub(crate) fn typed(index: usize, plain: bool) -> ScreenName {
    let name = NAMES[index];
    let name = if plain {
        name.to_lowercase().replace(' ', "")
    } else {
        name.to_owned()
    };
    ScreenName::parse(&name).unwrap()
}

fn edit() -> impl Strategy<Value = Edit> {
    let name = || (0..NAMES.len(), any::<bool>()).prop_map(|(n, plain)| typed(n, plain));
    let group = || (0..GROUPS.len()).prop_map(|n| GroupName::parse(GROUPS[n]).unwrap());
    prop_oneof![
        6 => (name(), group()).prop_map(|(name, group)| Edit::AddBuddy { name, group }),
        2 => name().prop_map(|name| Edit::RemoveBuddy { name }),
        1 => (name(), group()).prop_map(|(name, group)| Edit::MoveBuddy { name, group }),
        1 => group().prop_map(|group| Edit::AddGroup { group }),
        1 => group().prop_map(|group| Edit::RemoveGroup { group }),
        1 => (group(), group()).prop_map(|(group, to)| Edit::RenameGroup { group, to }),
        3 => name().prop_map(|name| Edit::Block { name }),
        3 => name().prop_map(|name| Edit::Unblock { name }),
        1 => Just(Edit::SetPrivacy(Privacy::Buddies)),
        2 => Just(Edit::SetPrivacy(Privacy::Everyone)),
        1 => "[a-z]{0,3}".prop_map(|text| Edit::SetProfile(Profile::parse(&text).unwrap())),
    ]
}

pub(crate) fn op() -> impl Strategy<Value = Op> {
    let who = || 0..PEOPLE;
    let anyone = || 0..NAMES.len();
    let state = prop_oneof![
        3 => Just(TypingState::Typing),
        1 => Just(TypingState::Paused),
        1 => Just(TypingState::Stopped),
    ];
    let back = prop_oneof![
        Just(Return::Resumed),
        Just(Return::Fresh),
        Just(Return::Reloaded)
    ];
    prop_oneof![
        6 => who().prop_map(Op::SignOn),
        2 => who().prop_map(Op::SignOff),
        1 => who().prop_map(Op::Kick),
        6 => (who(), back).prop_map(|(p, back)| Op::Attach(p, back)),
        3 => (who(), 0..6usize, 0..6usize).prop_map(|(p, got, sure)| Op::Die(p, got, sure)),
        4 => who().prop_map(Op::CatchUp),
        10 => (who(), anyone()).prop_map(|(p, q)| Op::Im(p, q)),
        5 => (who(), anyone(), state).prop_map(|(p, q, state)| Op::Typing(p, q, state)),
        3 => (who(), proptest::option::of(0..3u8)).prop_map(|(p, m)| Op::Away(p, m)),
        2 => (who(), proptest::option::of(0..100u64)).prop_map(|(p, s)| Op::Idle(p, s)),
        8 => (who(), anyone(), any::<bool>()).prop_map(|(p, q, anon)| Op::Warn(p, q, anon)),
        12 => (who(), edit()).prop_map(|(p, edit)| Op::Edit(p, edit)),
        2 => who().prop_map(Op::BotReplies),
        1 => Just(Op::Broadcast),
        5 => prop_oneof![0..3_000u64, 10_000..25_000u64, 60_000..600_000u64].prop_map(Op::Wait),
    ]
}
