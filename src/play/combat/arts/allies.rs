//! The allies won over the whole story, called into the last battle (Act3c_END_AllyAbilities.txt and the calls' own data). Once the
//! speech in their house is over every one of the party can call each of them: an action, no slot, a spot within eighteen metres. Each
//! comes once a fight, whoever calls, and comes again in the next while any of those it brought lives. Those who come alone fight at the
//! party's word; those who come in numbers fight of themselves.

use super::{apart, cast_at};
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{can_cast, cast, Turn, LOG};
use crate::play::{story, Player, Step};

/// The level of the last battle, the only one they are called in.
const LAST_BATTLE: &str = "END_Main";
/// The brain in its own mind: there are five turns to end it in, and every action goes into that.
const IN_ITS_MIND: &str = "S_END_MindBrain";
/// How far off an ally is called to, in metres, a little kept back of the calls' eighteen.
const CALLED_TO: f64 = 16.0;
/// How far short of the enemy it is called to, in metres: beside it, not on the ground it stands on.
const SHORT: f64 = 3.0;
/// How much higher or lower than the caller an enemy stands, in metres, for the ground between them to be no straight line: an ally is
/// then called to the caller's own floor.
const ONE_FLOOR: f64 = 1.5;
/// How many enemies there are at least for a call to be worth the blow it costs.
const ENOUGH: usize = 3;
/// How much life the enemies have left at least, taken together, for the same.
const LIFE: i64 = 150;
/// How many calls the game may refuse a turn before the turn is fought with blows.
const TRIES: usize = 2;
/// How far Rolan's pillar of fire reaches around its spot, in metres, and how far off it may be called down.
const FIRE: (f64, f64) = (6.0, 28.0);
/// How many enemies it has to catch.
const CAUGHT: usize = 2;
/// How far Isobel's healing goes, in metres, and the share of their life one has left at most for it to be spent on them.
const HEALING: (f64, f64) = (23.0, 0.35);

/// The Hellriders' call, and whom of the company it brings: called for, he is not had back by a save if he falls (the user's wish, 2026-12-24).
const HELLRIDERS: (&str, &str) = ("Target_END_AllyAbilities_VeteranSummon", "Zevlor");

/// How an ally is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// to a spot by the enemy
    Beside,
    /// on a crowd of enemies, with nobody of the party by them
    Crowd,
    /// on whoever of the party is badly hurt
    Hurt,
}

/// An ally's call.
#[derive(Debug, Clone, Copy)]
struct Call {
    /// its spell
    spell: &'static str,
    /// the statuses of the caller that bar it: called in this fight already, dead (the game's own spelling, word for word)
    bars: &'static [&'static str],
    /// how it is cast
    way: Way,
}

/// A call to a spot by the enemy.
const fn beside(spell: &'static str, bars: &'static [&'static str]) -> Call {
    Call { spell, bars, way: Way::Beside }
}

/// The calls, the strongest first. (Rolan's fire before anybody is called to stand in it. Left out: the Sharrans, the hag and the
/// vampire's beasts, whom this story has not won, and Voss' dragon, whose fire is a wall to be drawn.)
///
/// (Left out too: the company's own, who die in the fight as anybody called does, and are lost for good then: the owlbear's cub, called in
/// atop the brain, died there and the game was loaded back from the portal into its mind; Yurgir; and Mizora, whom the call leaves at one
/// hit point, 2026-12-17.)
const CALLS: [Call; 14] = [
    Call { spell: "Target_END_AllyAbility_IsobelHeal", bars: &["END_ALLYABILITIES_ISOBELALLYCONSUMED"], way: Way::Hurt },
    Call { spell: "Target_END_AllyAbility_RolanArtillery", bars: &["END_ALLYABILTIES_ROLANALLYCONSUMED"], way: Way::Crowd },
    beside("Target_END_AllyAbility_NightsongSummon", &["END_ALLYABILITIES_NIGHTSONGALLYINTERDICTED", "END_ALLYABILITIES_NIGHTSONGALLYCONSUMED"]),
    beside("Target_END_AllyAbility_SteelWatcherSummon", &["END_ALLYABILITIES_WATCHERALLYINTERDICTED", "END_ALLYABILITIES_WATCHERALLYCONSUMED"]),
    beside("Target_END_AllyAbilities_GurSummon", &["END_ALLYABILITIES_GURALLIESINTERDICTED", "END_ALLYABILITIES_VAMPIREALLIESINTERDICTED", "END_ALLYABILITIES_GURALLIESCONSUMED"]),
    // (Zevlor comes with them, one of the fifteen tieflings who must all live for "Leave No One Behind": they were left out till that was had, 2026-12-23.)
    beside(HELLRIDERS.0, &["END_ALLYABILITIES_VETERANALLIESINTERDICTED", "END_ALLYABILITIES_VERTERANALLIESCONSUMED"]),
    beside(
        "Target_END_AllyAbilities_FlamingFistSummon",
        &["END_ALLYABILITIES_FLAMINGFISTALLYINTERDICTED", "END_ALLYABILITIES_FLAMINGFISTABILITYINTERDICTED", "END_ALLYABILITIES_FLAMINGFISTALLYCONSUMED"],
    ),
    beside("Target_END_AllyAbilities_HarperSummon", &["END_ALLYABILITIES_HARPERABILITYINTERDICTED", "END_ALLYABILITIES_HARPERALLIESCONSUMED"]),
    beside("Target_END_AllyAbilities_WatchSummon", &["END_ALLYABILITIES_WATCHALLIESINTERDICTED", "END_ALLYABILITIES_WATCHALLIESCONSUMED"]),
    beside("Target_END_AllyAbilities_KuoToaSummon", &["END_ALLYABILITIES_KUOTOAINTERDICTED", "END_ALLYABILITIES_KUOTOACONSUMED"]),
    beside("Target_END_AllyAbilities_KeeneSummon", &["END_ALLYABILTIES_KEENEALLIESINTERDICTED", "END_ALLYABILTIES_KEENEALLIESCONSUMED"]),
    beside("Target_END_AllyAbilities_GrenediersSummon", &["END_ALLYABILITIES_GRENADIERALLIESINTERDICTED", "END_ALLYABILITIES_GRENADIERALLIESCONSUMED"]),
    beside("Target_END_AllyAbilities_ZhentarimSummon", &["END_ALLYABILTIES_ZHENTARIMALLIESINTERDICTED", "END_ALLYABILTIES_ZHENTARIMALLIESCONSUMED"]),
    // (Barred by the Sharrans' mark in the call's own data, marked with its own by the script.)
    beside("Target_END_AllyAbility_PhasmSummon", &["END_ALLYABILITIES_PHASMALLYINTERDICTED", "END_ALLYABILITIES_SHARALLIESINTERDICTED", "END_ALLYABILITIES_PHASMALLYCONSUMED"]),
];

/// Their spells, to be asked about with the others once a turn.
const SPELLS: [&str; CALLS.len()] = {
    let mut out = [""; CALLS.len()];
    let mut i = 0;
    while i < CALLS.len() {
        out[i] = CALLS[i].spell;
        i += 1;
    }
    out
};

/// The calls to be asked about in `level`: none but in the last battle's.
pub(in crate::play::combat) fn calls(level: Option<&str>) -> &'static [&'static str] {
    if level == Some(LAST_BATTLE) {
        &SPELLS
    } else {
        &[]
    }
}

/// Where an ally is called to by one at `here`, for an enemy at `foe`: short of the enemy, no farther off than a call goes, and on the
/// caller's own floor where the two do not stand on one.
fn spot(here: Pos, foe: Pos) -> Pos {
    let flat = ((foe[0] - here[0]).powi(2) + (foe[2] - here[2]).powi(2)).sqrt();
    let one_floor = (foe[1] - here[1]).abs() <= ONE_FLOOR;
    let far = if one_floor { (flat - SHORT).clamp(SHORT.min(flat), CALLED_TO) } else { SHORT.min(flat) };
    let share = if flat > 0.0 { far / flat } else { 0.0 };
    let rise = if one_floor { (foe[1] - here[1]) * share } else { 0.0 };
    [here[0] + (foe[0] - here[0]) * share, here[1] + rise, here[2] + (foe[2] - here[2]) * share]
}

/// The enemy in sight whom a pillar of fire catches with the most of the others, and none of `friends`; None where it catches too few.
fn crowd<'a>(foes: &'a [Foe], friends: &[Pos]) -> Option<&'a Foe> {
    let about = |at: Pos| foes.iter().filter(|f| apart(f.at, at) <= FIRE.0).count();
    foes.iter().filter(|f| f.seen && f.distance <= FIRE.1 && about(f.at) >= CAUGHT && friends.iter().all(|p| apart(*p, f.at) > FIRE.0 + 1.0)).max_by_key(|f| about(f.at))
}

/// Whether a fight against `foes` is one to call for help in.
fn worth_it(foes: &[Foe]) -> bool {
    let life = foes.iter().map(|f| f.hp).fold(0, i64::saturating_add);
    !foes.iter().any(|f| f.name.contains(IN_ITS_MIND)) && (foes.len() >= ENOUGH || life >= LIFE)
}

/// Has `who` call one of the allies into the last battle; the step, or None where there is none to call, or no need to.
pub(in crate::play::combat) fn call(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let tried = t.used.iter().filter(|u| SPELLS.contains(&u.as_str())).count();
    if calls(player.state.level.as_deref()).is_empty() || t.actions == 0 || t.blows > 0 || tried >= TRIES || !worth_it(foes) {
        return Ok(None);
    }
    let Some(near) = foes.iter().filter(|f| f.seen).min_by(|a, b| a.distance.total_cmp(&b.distance)) else { return Ok(None) };
    let Some(here) = player.bridge.position(who)? else { return Ok(None) };
    for call in CALLS {
        // (Once a fight, whoever calls: a call that brings nobody (all those it brought are dead, and the game does not bar it then: the
        // Gur's call is checked against the Harpers' marks) was made by every member every turn atop the brain, and nothing was struck,
        // 2026-12-17.)
        let once = (String::new(), call.spell.to_string());
        if t.used.iter().any(|u| u == call.spell) || player.combat.used.contains(&once) {
            continue;
        }
        let Some(cost) = can_cast(player, who, t, call.spell, 0.0)? else { continue };
        let mut barred = false;
        for bar in call.bars {
            barred = barred || player.bridge.has_status(who, bar)?;
        }
        if barred {
            continue;
        }
        let members = story::party(player)?;
        match call.way {
            Way::Hurt => {
                let names: Vec<&str> = members.iter().map(String::as_str).collect();
                let states = tactics::healths(player, who, &names)?;
                let hurt = names.iter().zip(states).filter_map(|(n, s)| s.filter(|(share, d, _)| *share <= HEALING.1 && *d <= HEALING.0).map(|(share, ..)| (*n, share)));
                let Some((hurt, _)) = hurt.min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                log_info!(LOG, "{who} calls on Isobel to heal {hurt}");
                t.used.push(call.spell.to_string());
                cast(player, who, t, call.spell, &cost, hurt)?;
            }
            Way::Crowd => {
                let mut friends = Vec::new();
                for m in &members {
                    friends.extend(player.bridge.position(m)?);
                }
                let Some(foe) = crowd(foes, &friends) else { continue };
                log_info!(LOG, "{who} calls Rolan's fire down on {} and those about", foe.name);
                t.used.push(call.spell.to_string());
                cast_at(player, who, t, call.spell, &cost, foe.at)?;
            }
            Way::Beside => {
                log_info!(LOG, "{who} calls an ally in against {}: {}", near.name, call.spell);
                t.used.push(call.spell.to_string());
                cast_at(player, who, t, call.spell, &cost, spot(here, near.at))?;
                if call.spell == HELLRIDERS.0 {
                    player.kept.let_be.insert(HELLRIDERS.1);
                }
            }
        }
        player.combat.used.insert(once);
        return Ok(Some(Step::Acted(format!("called an ally: {}", call.spell))));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy in sight at `at`, seen from the origin.
    fn foe(at: Pos, hp: i64) -> Foe {
        Foe { name: "S_END_Courtyard_Cultist_001".into(), distance: apart([0.0; 3], at), hp, seen: true, at, asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn an_ally_is_called_to_a_spot_short_of_the_enemy_and_within_the_call() {
        assert_eq!(spot([0.0; 3], [10.0, 0.0, 0.0]), [7.0, 0.0, 0.0]);
        assert_eq!(spot([0.0; 3], [40.0, 0.0, 0.0])[0], CALLED_TO, "no farther than a call goes");
        let below = spot([0.0, 5.0, 0.0], [10.0, 0.0, 0.0]);
        assert_eq!((below[0], below[1]), (SHORT, 5.0), "on the caller's own floor, not in the air between");
        assert_eq!(spot([1.0; 3], [1.0; 3]), [1.0; 3]);
    }

    #[test]
    fn rolans_fire_falls_on_a_crowd_and_on_none_of_the_party() {
        let foes = [foe([10.0, 0.0, 0.0], 50), foe([13.0, 0.0, 0.0], 50), foe([40.0, 0.0, 0.0], 50)];
        assert!(crowd(&foes, &[[0.0; 3]]).is_some_and(|f| f.at[0] < 20.0));
        assert!(crowd(&foes, &[[9.0, 0.0, 0.0]]).is_none(), "one of the party stands in it");
        assert!(crowd(&foes[1..], &[]).is_none(), "one alone is not worth it");
    }

    #[test]
    fn help_is_called_for_in_a_battle_and_not_in_the_brains_mind() {
        assert!(worth_it(&[foe([5.0; 3], 20), foe([6.0; 3], 20), foe([7.0; 3], 20)]));
        assert!(worth_it(&[foe([5.0; 3], 300)]));
        assert!(!worth_it(&[foe([5.0; 3], 30)]), "one nearly beaten");
        assert!(!worth_it(&[Foe { name: "S_END_MindBrain_f8bb04a3-22e5-41b0-aed7-5dcf852343d1".into(), ..foe([5.0; 3], 400) }]));
    }

    #[test]
    fn the_calls_are_asked_about_in_the_last_battle_alone() {
        assert!(calls(Some("CTY_Main_A")).is_empty() && calls(None).is_empty());
        let asked = calls(Some(LAST_BATTLE));
        assert!(asked.len() == CALLS.len() && asked.iter().all(|s| s.starts_with("Target_END_AllyAbilit")));
        assert!(!CALLS.iter().any(|c| ["OwlbearCub", "Orthon", "Mizora"].iter().any(|own| c.spell.contains(own))), "none of the company is called in");
    }
}
