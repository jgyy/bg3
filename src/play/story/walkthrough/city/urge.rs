//! A campaign led by the Dark Urge: how it is told, whom it walks with, and the steps only it has. (What is said in its talks is in `dialog::urge`.)
//!
//! The four achievements no other lead of the bot's gets ("Embrace Your Urge", "Sins of the Father", "Hot Date" and, on Tactician, "Critical Hit") are to be had in one such
//! campaign, in this order: Karlach courted from the tieflings' celebration on, her engine mended twice by Dammon, the night by the fire in the cursed lands that makes them
//! partners (Act2_CAMP.txt, `NIGHT_Karlach_TheForgingOfTheHeart`), the night at the town from the Lower City's camp (Act3b_Camp.txt, `NIGHT_Karlach_ANightAtTheTown`), then
//! Orin, the father's gift, and the brain claimed for him. With the gift taken the story itself takes from the party whoever will not have it
//! (LOW_BhaalTemple_PostBattleDarkUrge_Acceptance: Jaheira and Minsc come back with the Harpers to kill the host, whatever is said), and no save has them back.

use std::sync::{Mutex, PoisonError};

use serde_json::{json, Value};

use super::super::progress::{done, open};
use super::super::quests::HEART_TWO;
use super::super::{plain, Done, Goal, Objective, KARLACH, MAIN_LINE};
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::play::Player;

/// The tag the game puts on whoever plays the Dark Urge, whatever shape they are in (GLO_Origin_DarkUrge.txt: `DB_ORI_DarkUrge`).
const REALLY_DARK_URGE: &str = "REALLY_DARK_URGE_cd611d7d-b67d-42b4-a75c-a0c6091ef8a2";
/// Set once the Dark Urge has taken Bhaal's gift.
const FATHER_ACCEPTED: &str = "ORI_DarkUrge_State_BhaalAccepted_904c45e0-bb06-40ed-b5d7-4f1c851b9d86";
/// Set once it has refused it (and died of it, and been woken): neither achievement of the two is to be had any more.
pub(in crate::play::story::walkthrough) const FATHER_REFUSED: &str = "ORI_DarkUrge_State_BhaalResisted_74944ac3-1ea0-4eae-9653-1f1319f8646b";
/// Set once Orin has struck the Dark Urge down in their duel: the father has nothing but contempt for it then.
pub(in crate::play::story::walkthrough) const BEATEN_BY_ORIN: &str = "LOW_BhaalTemple_State_DUDefeatedByOrin_a09d2272-853e-4d46-a7de-27c8f2f9895c";

/// Set on the host once Karlach and it are courting.
const COURTING: &str = "ORI_State_DatingKarlach_f24c3f3e-7287-4908-84bf-ba314921f5ee";
/// Set on the host once they are partners.
const PARTNERS: &str = "ORI_State_PartneredWithKarlach_d9ff60fa-0af9-45d7-99b4-bd7c3f80ed12";
/// Set on the host once they went out to the town: "Hot Date".
const WENT_OUT: &str = "ORI_Karlach_State_WentToDate_b30f31df-474f-15f3-9bfb-1fc2983c846a";
/// Set once the tieflings have asked the party to celebrate the goblins' end with them (the camp's next night).
const INVITED: &str = "DEN_AttackOnDen_Event_TieflingPartyInvitation_545593fd-42e6-15c1-1e96-18e0e0be0443";
/// Set once the tieflings have taken the road: their celebration is over, or never was.
const TIEFLINGS_GONE: &str = "DEN_TieflingRefugees_State_LeftDen_003b304b-f058-4f8a-b9fa-a097e1b6b395";

/// What there is to know of the lead of the campaign under way (looked at now and then, see [`look`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Lead {
    /// whether it is the Dark Urge
    pub(crate) urge: bool,
    /// whether it has taken Bhaal's gift: Jaheira and Minsc are its enemies from then on, and whoever leaves it is not had back
    pub(crate) accepted: bool,
}

/// Whether the Dark Urge leads the campaign under way, asked of the game now.
pub(crate) fn leads(player: &Player) -> Result<bool, BridgeError> {
    match player.story.host() {
        Some(host) => player.bridge.tagged(host, REALLY_DARK_URGE),
        None => Ok(false),
    }
}

/// Who the Dark Urge is, by their id, where one leads the campaign under way.
static URGE: Mutex<Option<String>> = Mutex::new(None);

/// Whether `who` is the Dark Urge leading the campaign under way: a sorcerer, as the game makes it. (Told by the companions' names alone who casts, it was taken
/// for one who fights with a weapon, and shot its crossbow through every fight of the prologue, no spell cast, 2026-12-23.)
pub(crate) fn sorcerer(who: &str) -> bool {
    URGE.lock().unwrap_or_else(PoisonError::into_inner).as_deref().is_some_and(|urge| urge == guid(who))
}

/// What there is to know of the lead now.
pub(crate) fn look(player: &Player) -> Result<Lead, BridgeError> {
    let urge = leads(player)?;
    *URGE.lock().unwrap_or_else(PoisonError::into_inner) = player.story.host().filter(|_| urge).map(|host| guid(host).to_string());
    Ok(Lead { urge, accepted: urge && player.bridge.flag(FATHER_ACCEPTED, crate::play::story::NULL_GUID)? })
}

/// Whom the Dark Urge has a word with in the camp's night before it sleeps, as `upkeep` keeps such words: who, the flag that makes it due and the one that ends it. Karlach, on
/// the nights the tieflings' celebration may fall on, until the two are courting (only there does she ask). None for any other lead.
pub(crate) fn courted(player: &Player, host: &str) -> Result<Option<(&'static str, &'static str, &'static str)>, BridgeError> {
    Ok(if player.story.lead.urge && !player.bridge.flag(COURTING, host)? { Some((KARLACH, INVITED, TIEFLINGS_GONE)) } else { None })
}

/// Whether `who`, whom the Dark Urge courts, thinks at least this well of it: held to be so where it leads no campaign, and once the two are courting.
pub(in crate::play::story::walkthrough) fn liked(player: &Player, host: &str, who: &str, least: i64) -> Result<bool, BridgeError> {
    if !player.story.lead.urge || player.bridge.flag(COURTING, host)? {
        return Ok(true);
    }
    let rating = player.bridge.query("GetApprovalRating", &[json!(who), json!(host), Value::Null])?;
    Ok(rating.and_then(|a| a.get(2).and_then(Value::as_i64)).is_some_and(|rating| rating >= least))
}

/// The first act's steps that bring Karlach into the party, in their order.
const TO_HER: [&str; 2] = ["strike down the false paladins at the tollhouse", "recruit Karlach"];

/// What a campaign the Dark Urge leads does in the wild country before anything else once the party is strong enough for it: the way to Karlach. (She asks for the night of
/// the tieflings' feast only of a host she thinks well of, 20 at least, and what she thinks is made of what is said and done with her by. Left to the nearest-first order
/// she came along once the grove and the goblins' road were all talked through, and "Hot Date" would have hung on what was left, 2026-12-23. "make sure this round focus
/// on all remaining steam achievements", the user.) A quest's step under way is ended first; only the roaming is left for it.
pub(in crate::play::story::walkthrough) fn pressing(player: &mut Player, host: &str, level: &str) -> Result<Option<&'static Objective>, BridgeError> {
    if level != "WLD_Main_A" || !player.story.lead.urge {
        return Ok(None);
    }
    if player.story.current().is_some_and(|o| !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_)) && !TO_HER.contains(&o.name)) {
        return Ok(None);
    }
    for name in TO_HER {
        let Some(step) = MAIN_LINE.iter().find(|o| o.name == name) else { continue };
        if player.story.given_up.contains_key(name) || done(player, host, level, step)? {
            continue;
        }
        return Ok(if open(player, host, level, step)? { Some(step) } else { None });
    }
    Ok(None)
}

/// The night by the fire in the cursed lands, Karlach's engine mended for good: done at once for whoever is not courting her.
pub(in crate::play::story::walkthrough) const FIRE: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&Done::Flag(HEART_TWO)),
    ..plain("sleep for Karlach's night by the fire", "SCL_Main_A", Goal::Nights, Done::Either(&Done::Flag(PARTNERS), &Done::Unset(COURTING)))
}];

/// The night at the town, from the camp in the Lower City, before Orin is gone to: done at once for whoever is not her partner.
pub(in crate::play::story::walkthrough) const TOWN: &[Objective] =
    &[Objective { optional: true, ..plain("take Karlach out to the town", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Flag(WENT_OUT), &Done::Unset(PARTNERS))) }];

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the step of this name stands in the main line.
    fn at(name: &str) -> usize {
        MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"))
    }

    #[test]
    fn the_way_to_karlach_is_two_steps_of_the_line() {
        assert!(at(TO_HER[0]) < at(TO_HER[1]));
        assert!(TO_HER.iter().all(|name| MAIN_LINE[at(name)].level == "WLD_Main_A"));
    }

    #[test]
    fn karlach_is_mended_then_a_partner_then_taken_out_all_before_orin() {
        let order = [
            "have Dammon finish Karlach's engine at Last Light",
            "sleep for Karlach's night by the fire",
            "take the road to Baldur's Gate",
            "take Karlach out to the town",
            "go to Orin in her temple",
        ];
        assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "in this order");
    }

    #[test]
    fn a_lead_who_does_not_court_her_sleeps_no_night_for_it() {
        for o in FIRE.iter().chain(TOWN) {
            assert!(matches!(o.done, Done::Either(_, &Done::Unset(_))), "{}: done with where nothing was begun", o.name);
            assert!(o.optional, "{}: the story does not wait for it", o.name);
        }
    }

    #[test]
    fn orin_s_steps_are_taken_back_where_the_father_is_lost() {
        for name in ["go to Orin in her temple", "kill Orin"] {
            let undo = MAIN_LINE[at(name)].undo;
            assert!([BEATEN_BY_ORIN, FATHER_REFUSED].iter().all(|flag| undo.contains(flag)), "{name}: an older save is loaded for it");
        }
    }

    #[test]
    fn every_flag_ends_in_its_guid() {
        for flag in [REALLY_DARK_URGE, FATHER_ACCEPTED, FATHER_REFUSED, BEATEN_BY_ORIN, COURTING, PARTNERS, WENT_OUT, INVITED, TIEFLINGS_GONE] {
            assert!(flag.len() > 37 && flag.as_bytes()[flag.len() - 37] == b'_', "{flag}");
        }
    }
}
