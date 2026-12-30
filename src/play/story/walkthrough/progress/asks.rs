//! What the game is asked for a step's condition, put together so that the whole line is asked about in one request.

use serde_json::{json, Value};

use super::super::{Done, MAIN_LINE};
use super::UNSET_HOLDS;
use crate::bridge::BridgeError;
use crate::play::story::{HOST, NULL_GUID};
use crate::play::Player;

/// Whom a condition's `who` names: the party's leader by [`HOST`], whoever leads it in this campaign.
pub(super) fn whom<'a>(who: &'a str, host: &'a str) -> &'a str {
    if who == HOST {
        host
    } else {
        who
    }
}

/// The questions [`super::holds`] will put to the game for `done`, as it puts them (a flag already known is not asked about).
fn asks(player: &Player, host: &str, done: &Done, out: &mut Vec<(&'static str, Vec<Value>)>) {
    let about = |query: &'static str, obj: &str| (query, vec![json!(obj), Value::Null]);
    match *done {
        Done::Either(a, b) | Done::Both(a, b) => {
            asks(player, host, a, out);
            asks(player, host, b, out);
        }
        Done::Flag(flag) | Done::Unset(flag) => {
            let known = player.state.flags.contains(flag) || player.state.flags.unset_within(flag, UNSET_HOLDS);
            if !known {
                out.extend([NULL_GUID, host].map(|owner| ("GetFlag", vec![json!(flag), json!(owner), Value::Null])));
            }
        }
        Done::InParty(c) | Done::Apart(c) => out.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null])),
        Done::Astray(c) | Done::Home(c) => out.extend([("IsPartyMember", vec![json!(c), json!(0), Value::Null]), ("GetDistanceTo", vec![json!(c), json!(super::super::WITHERS), Value::Null])]),
        Done::Near(obj, _) | Done::Far(obj, _) => out.push(("GetDistanceTo", vec![json!(host), json!(obj), Value::Null])),
        Done::Destroyed(obj) => out.push(about("IsDestroyed", obj)),
        Done::Dead(who) => out.push(about("IsDead", who)),
        Done::Opened(door) => out.extend([about("IsOpened", door), about("IsDestroyed", door), about("IsLocked", door)]),
        Done::There(obj) | Done::Gone(obj) => out.push(about("IsOnStage", obj)),
        Done::Level(_) | Done::PartyLevel(_) | Done::PrisonLevel => out.push(about("GetLevel", host)),
        Done::On(flag, obj) => out.push(("GetFlag", vec![json!(flag), json!(whom(obj, host)), Value::Null])),
        Done::Status(status, who) => out.push(("HasActiveStatus", vec![json!(who), json!(status), Value::Null])),
        Done::Step(quest, step) => out.push(("QuestUpdateIsUnlocked", vec![json!(host), json!(quest), json!(step), Value::Null])),
        Done::Below(_) | Done::Above(_) => out.push(("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null])),
        Done::LeftLevel(_)
        | Done::GivenUp(_)
        | Done::Held(_)
        | Done::Lacks(_)
        | Done::Purse(..)
        | Done::Laid(..)
        | Done::AllNear(..)
        | Done::Looked(..)
        | Done::SetFoot(_)
        | Done::Waypoint(_)
        | Done::Emptied(_)
        | Done::Owed(_)
        | Done::Liked(..)
        | Done::Had(_) => {}
        Done::Facing(..) => {}
    }
}

/// Whether `need` asks for a quest owed somewhere ([`Done::Owed`]), alone or with another.
pub(super) fn for_quests(need: &Done) -> bool {
    match need {
        Done::Owed(_) => true,
        Done::Both(a, b) | Done::Either(a, b) => for_quests(a) || for_quests(b),
        _ => false,
    }
}

/// Asks in one request what the level's objectives will be told done by: asked one by one at every step, each a tick of
/// the game, they made each step a large part of a second, the party standing meanwhile.
pub(super) fn foresee(player: &Player, host: &str, level: &str) -> Result<(), BridgeError> {
    let mut all = Vec::new();
    for o in MAIN_LINE.iter().filter(|o| o.level == level && !player.story.given_up.contains_key(o.name)) {
        asks(player, host, &o.done, &mut all);
        if let Some(need) = o.needs {
            asks(player, host, need, &mut all);
        }
    }
    player.bridge.ask_ahead(&all)
}

#[cfg(test)]
mod tests {
    use super::super::guest;

    #[test]
    fn who_follows_the_party_for_a_while_is_no_measure_of_it() {
        for with in ["S_Player_Wyll_c774d764", "S_GLO_Halsin_7628bc0e", "58a69333-40bf-8358-1d17-fff240d7fb12", "Tieflings_Male_Player_3f2a"] {
            assert!(!guest(with), "{with} is one of the company");
        }
        for follower in ["S_LOW_GondianWorker08_Leader_3607ec31", "S_GOB_DrowCommander_25721313", "S_Hirelings_Bard_1"] {
            assert!(guest(follower), "{follower} walks with it for a while");
        }
    }
}
