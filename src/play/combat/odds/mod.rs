//! In what order the enemies fall, and what came of each fight.
//!
//! Every enemy strikes until it is down, so what a fight costs the party is each one's blows for as many rounds as it stands. That sum is least when they are
//! struck down in the order of what each takes to fell against what it does meanwhile (Smith's rule, of the jobs a workshop takes on): not the one with the fewest hit points,
//! but the one whose fall spares the party most for each blow spent. A mage of thirty hit points goes before a lackey of twenty-five, and eight lackeys before their
//! captain of two hundred.

pub(in crate::play::combat) mod sums;
pub(crate) mod tale;

use serde_json::json;

use super::tactics::{Foe, SPELL_RANGE};
use super::LOG;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::Player;

/// The tag of those the story lets call for help (GLO_CombatNPCs.txt): one shouts, and whoever is called comes a turn later unless it fell meanwhile. The hook horrors under the Sussur tree have
/// it, Ketheric's hound, Gortash, the High Hall's ghouls and its four callers, whose call brings the whole courtyard.
const CALLS: &str = "AI_HINT_CALLFORHELP_527e1935-b73d-41e1-97e8-4b90e45b00a1";

/// What one of the party strikes for in a round, for each level (the hunt's measure, `story::hunt::STRIKES`), and at the least.
const ROUND: (f64, f64) = (2.75, 7.0);
/// What an enemy strikes for in a round: so much, for each of its levels and for each of its hit points (`story::hunt::STRIKES_BACK`).
const BLOWS: (f64, f64, f64) = (1.8, 1.0, 0.05);
/// How many times that one does whose name says it casts, heals or shoots: its harm reaches everybody, and it stands behind the others.
const APART: f64 = 1.5;
/// Parts of the names of such.
const CASTS: [&str; 20] = [
    "Mage",
    "Caster",
    "Wizard",
    "Sorcerer",
    "Warlock",
    "Shaman",
    "Priest",
    "Cleric",
    "Healer",
    "Acolyte",
    "Necromancer",
    "Witch",
    "Druid",
    "Archer",
    "Ranger",
    "Sniper",
    "Arcanist",
    "Spellslinger",
    "Oracle",
    "Bard",
];

/// What `foe` does to the party in a round, in hit points, about: hurt or not, it strikes as hard.
fn danger(foe: &Foe) -> f64 {
    let apart = if CASTS.iter().any(|kind| foe.name.contains(kind)) { APART } else { 1.0 };
    (BLOWS.0 + BLOWS.1 * foe.level.max(1) as f64 + BLOWS.2 * foe.whole.max(foe.hp).clamp(0, 1000) as f64) * apart
}

/// How often a blow lands where [`ROUND`] was measured, about.
const USUAL: f64 = 0.65;

/// How many rounds one of the party (a match for `foe`) takes to fell it: one at the least. (The better its armour, the fewer blows land: a cambion in plate is a longer work than an ogre of
/// as many hit points.)
fn rounds(foe: &Foe) -> f64 {
    let lands = if foe.guard > 0 { sums::hits(3 + sums::proficiency(foe.level), foe.guard) / USUAL } else { 1.0 };
    (foe.hp.max(1) as f64 / ((ROUND.0 * foe.level.max(1) as f64).max(ROUND.1) * lands)).max(1.0)
}

/// What it costs to leave the others for `foe`: the rounds it takes to fell, for each hit point its fall spares a round. The least of the enemies goes first.
fn cost(foe: &Foe) -> f64 {
    rounds(foe) / danger(foe)
}

/// Which of two enemies is struck first: the one whose fall spares the party more for what it takes, then the one with less life, then the nearer.
pub(super) fn first(a: &Foe, b: &Foe) -> std::cmp::Ordering {
    cost(a).total_cmp(&cost(b)).then(a.hp.cmp(&b.hp)).then(a.distance.total_cmp(&b.distance))
}

/// The names of those of `foes` in sight and within a spell's reach who may call others into the fight, the weakest first: struck down before anybody else, as nobody they would have called
/// has to be fought. Each is asked about once a fight.
pub(super) fn callers(player: &mut Player, foes: &[Foe]) -> Result<Vec<String>, BridgeError> {
    let unknown: Vec<&Foe> = foes.iter().filter(|f| !player.combat.callers.contains_key(&f.name)).collect();
    if !unknown.is_empty() {
        let asks: Vec<serde_json::Value> = unknown.iter().map(|f| json!({ "query": "IsTagged", "args": [f.name, CALLS, null] })).collect();
        for (foe, answer) in unknown.iter().zip(player.bridge.batch(&asks)?) {
            let calls = answer.pointer("/args/2").and_then(serde_json::Value::as_i64) == Some(1);
            if calls {
                log_info!(LOG, "{} may call others into the fight: struck down first once in sight", foe.name);
            }
            player.combat.callers.insert(foe.name.clone(), calls);
        }
    }
    let mut out: Vec<&Foe> = foes.iter().filter(|f| f.seen && !f.asleep && f.distance <= SPELL_RANGE && player.combat.callers.get(&f.name) == Some(&true)).collect();
    out.sort_by_key(|f| f.hp);
    Ok(out.into_iter().map(|f| f.name.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy with these hit points and level.
    fn foe(name: &str, hp: i64, level: i64) -> Foe {
        Foe { name: name.into(), distance: 5.0, hp, seen: true, at: [5.0, 0.0, 0.0], asleep: false, controller: false, level, whole: hp, guard: 0 }
    }

    /// The names in the order they are struck.
    fn order(mut foes: Vec<Foe>) -> Vec<String> {
        foes.sort_by(first);
        foes.into_iter().map(|f| f.name).collect()
    }

    /// What the party takes when enemies of these fall one after another, one of the party striking.
    fn taken(foes: &[Foe]) -> f64 {
        let mut passed = 0.0;
        foes.iter()
            .map(|f| {
                passed += rounds(f);
                passed * danger(f)
            })
            .sum()
    }

    #[test]
    fn whoever_is_easier_hit_falls_first() {
        let plate = Foe { guard: 20, ..foe("S_Guard_Plate", 40, 5) };
        let rags = Foe { guard: 11, ..foe("S_Guard_Rags", 50, 5) };
        assert_eq!(order(vec![plate, rags]), ["S_Guard_Rags", "S_Guard_Plate"]);
    }

    #[test]
    fn whoever_does_more_harm_for_its_life_falls_first() {
        assert_eq!(order(vec![foe("S_Lackey", 25, 5), foe("S_Moonrise_Mage", 30, 5)]), ["S_Moonrise_Mage", "S_Lackey"]);
        assert_eq!(order(vec![foe("S_Captain", 200, 9), foe("S_Lackey_1", 30, 7), foe("S_Lackey_2", 22, 7)]), ["S_Lackey_2", "S_Lackey_1", "S_Captain"], "the captain after his men");
        assert_eq!(order(vec![foe("S_Goblin_1", 9, 1), foe("S_Goblin_2", 5, 1)]), ["S_Goblin_2", "S_Goblin_1"], "of a kind: the weaker, as ever");
        let hurt = Foe { hp: 60, ..foe("S_Ogre_Hurt", 120, 6) };
        assert_eq!(order(vec![foe("S_Ogre", 120, 6), hurt]), ["S_Ogre_Hurt", "S_Ogre"], "what was begun is ended");
        assert_eq!(order(vec![foe("S_Rat", 3, 1), foe("S_Knight", 8, 9)]), ["S_Knight", "S_Rat"], "a blow each: the one that strikes harder");
    }

    #[test]
    fn no_other_order_costs_the_party_less() {
        let foes = vec![foe("S_Mage", 38, 8), foe("S_Ogre", 90, 6), foe("S_Rat", 4, 1), foe("S_Guard", 44, 7)];
        let mut ours = foes.clone();
        ours.sort_by(first);
        let best = taken(&ours);
        let mut weakest = foes.clone();
        weakest.sort_by_key(|f| f.hp);
        assert!(best <= taken(&weakest) + 1e-9, "at least as good as the weakest first");
        for a in 0..4 {
            for b in (0..4).filter(|b| *b != a) {
                for c in (0..4).filter(|c| *c != a && *c != b) {
                    let d = 6 - a - b - c;
                    assert!(best <= taken(&[foes[a].clone(), foes[b].clone(), foes[c].clone(), foes[d].clone()]) + 1e-9);
                }
            }
        }
    }
}
