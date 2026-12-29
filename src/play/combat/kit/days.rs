//! What the packs' potions and scrolls are for out of a fight, one thing at a look:
//! - a cure: one poisoned drinks an antidote or a remedial potion, one blinded or diseased a remedial potion (its own,
//!   or handed to it); one turned to stone is rubbed with the oil of the basilisk by whoever carries it; one cursed has
//!   the scroll of remove curse read over it, and one a book of the dead has cursed the spell itself, by whoever knows it;
//! - the potion of everlasting vigour (its strength stays for good) drunk by one who fights with weapons;
//! - a scroll whose spell lasts until the next long rest read by one who lacks it: false life, aid;
//! - a potion of angelic slumber or reprieve drunk by a caster most of whose spell slots are spent (two turns asleep,
//!   then a long rest's or a short rest's worth is back: a night in camp saved);
//! - before a hard fight, a scroll that calls a helper to fight beside the party until the next long rest read by
//!   whoever carries it: an elemental, an azer, a quasit (one of each a day);
//! - before a hard fight, a cleric's death ward laid on two of the party (the host first): whoever it is laid on who falls
//!   in the fight stands up again at one hit point, once.

use serde_json::{json, Value};

use super::super::budget;
use super::super::tactics;
use super::wards::{afflicted, AILING, ANTITOXIN, POISONED, REMEDY};
use super::{short, spend};
use crate::bridge::osi::{flat_distance, guid, same};
use crate::bridge::BridgeError;
use crate::play::Player;

/// The oil of the basilisk and the spell it is rubbed on with (it turns stone back to flesh).
const BASILISK: (&str, &str) = ("CONS_Oil_Of_The_Basilisk_212ca846-4766-4370-8847-454e59751598", "Target_Oil_Of_The_Basilisk");
/// The scroll of remove curse and its spell.
const UNCURSE: (&str, &str) = ("LOOT_SCROLL_RemoveCurse_dea31400-25e5-4e69-bb76-14430fe46673", "Target_RemoveCurse");
/// What a book of the dead leaves on its reader, the Necromancy of Thay and the Tharchiate Codex: no rest takes it off, the spell of [`UNCURSE`] does.
const BOOKS_CURSES: [&str; 3] = ["GLO_DANGEROUSBOOK_MADNESS", "GLO_DANGEROUSBOOK_MAJORMADNESS", "CURSEDTOME_THARCHIATE_CODEX"];
/// The groups of the statuses of one turned to stone, and of one cursed.
const STONE_AND_CURSE: [&str; 2] = ["SG_Petrified", "SG_Cursed"];
/// The potion of everlasting vigour, and the status that tells it was drunk.
const VIGOUR: (&str, &str) = ("CONS_Potion_Blood_Astarion_cc426fc4-a82e-4375-8a77-31f2344b71b4", "MOO_POTION_BLOODOPTION_ASTARION");
/// The scrolls whose spell lasts until the next long rest, read on oneself: template, spell, status.
const DAY_SCROLLS: [(&str, &str, &str); 2] =
    [("LOOT_SCROLL_FalseLife_7d76665a-3b9e-4495-a3c6-a05340704194", "Shout_FalseLife", "FALSE_LIFE"), ("LOOT_SCROLL_Aid_3e85f140-2284-430b-b11f-2126cd85b567", "Shout_Aid", "AID")];
/// The potion of angelic slumber (a long rest's worth) and the potion of angelic reprieve (a short rest's, with the
/// spell slots of the first two levels).
const ANGELIC: [&str; 2] = ["ALCH_Solution_Potion_Rest_Greater_4d801c1a-691e-47c8-88e7-78367b4e2c8e", "ALCH_Solution_Potion_Rest_Lesser_b0ff8d30-5825-49d4-8cd4-ebf3a3d0a024"];
/// How much of its spell slots a caster has left at most to drink an angelic potion.
const SPENT: f64 = 0.4;
/// The scrolls that call a helper: template, the spell (of the choice a scroll gives, the one that stands longest in a
/// fight), and what it is written down under until the next long rest.
const HELPERS: [(&str, &str, &str); 3] = [
    ("LOOT_SCROLL_ConjureElemental_c0e92dfa-29cf-46e8-8b35-8bded679df64", "Target_ConjureElemental_Elemental_Earth", "kit:elemental"),
    ("LOOT_SCROLL_ConjureMinorElemental_a30864e5-06f0-4d14-9ea4-cb6870c0ddfe", "Target_ConjureElementals_Minor_Azer", "kit:azer"),
    ("LOOT_SCROLL_SummonQuasit_f912ea9b-0e2f-45b4-b12d-fa6ec89dc758", "Target_Summon_Quasit", "kit:quasit"),
];
/// The scroll that calls Shovel, the quasit of the apothecary's cellar: read for an objective alone.
const SHOVEL: (&str, &str, &str) = ("QUEST_FOR_SCROLL_SummonQuasit_6b881dce-b87f-4c3c-aa98-7ba4b07c009b", "Target_FOR_ThayanCellar_SummonQuasit", "kit:shovel");
/// The scroll of disguise self, the spell of the choice it gives that makes a gnome of whoever reads it (small enough for a hole in a
/// wall), the status it leaves, and what it is written down under until the next long rest.
const GNOME: (&str, &str, &str, &str) = ("LOOT_SCROLL_DisguiseSelf_b3376ca4-393c-4191-aa67-a02c94d6a236", "Shout_DisguiseSelf_Gnome_Female", "DISGUISE_SELF_GNOME_FEMALE", "kit:gnome");
/// The scroll of Feather Fall, its spell (which holds for those near as well), the status it leaves, and what it is written down under until the next long rest.
const FEATHERS: (&str, &str, &str, &str) = ("LOOT_SCROLL_FeatherFall_82cbfcd2-cf80-4acd-9f1f-51835693b0e6", "Shout_FeatherFall", "FEATHER_FALL", "kit:feathers");
/// The cleric's death ward (a spell of the fourth level, a touch, that lasts until the next long rest), the status it leaves, and what it is written
/// down under until the next long rest.
const DEATH_WARD: (&str, &str, &str) = ("Target_DeathWard", "DEATH_WARD", "kit:death-ward");
/// How many of the party a death ward is laid on before a hard fight (the slots are the cleric's healing too).
const WARDED: usize = 2;
/// What a mind flayer of the party's own knows, and nobody else.
const FLAYER: &str = "Projectile_Levitate_Mindflayer";
/// How far from its caller a helper is called to stand, in metres, and how many spots about it are tried.
const CALLED: (f64, u32) = (2.5, 8);

/// Those bought, and how many of each: a rest in a bottle, and the helper that stands longest.
pub(super) fn shopping() -> Vec<(&'static str, i64)> {
    vec![(ANGELIC[0], 2), (HELPERS[0].0, 1), (ANGELIC[1], 2)]
}

/// The templates of what is used out of a fight by whoever needs it.
pub(super) fn templates() -> Vec<&'static str> {
    let scrolls = DAY_SCROLLS.iter().map(|(t, _, _)| *t).chain(HELPERS.iter().map(|(t, _, _)| *t));
    [ANTITOXIN, REMEDY, BASILISK.0, UNCURSE.0, VIGOUR.0].into_iter().chain(scrolls).chain(ANGELIC).collect()
}

/// Who of `members` holds one of `template`, and the item: `first` before the others.
fn holder<'a>(player: &Player, members: &'a [String], template: &str, first: &str) -> Result<Option<(&'a String, String)>, BridgeError> {
    let held = player.bridge.items_in_inventories(&members.iter().map(|m| (template, m.as_str())).collect::<Vec<_>>())?;
    let mut found: Vec<(&String, String)> = members.iter().zip(held).filter_map(|(m, item)| item.map(|i| (m, i))).collect();
    found.sort_by_key(|(m, _)| !same(m, first));
    Ok(found.into_iter().next())
}

/// Has `member` drink one of `template` from its own pack, or handed it from another's (drunk at the next look); what
/// was done, if any of the party holds one.
fn drunk(player: &Player, members: &[String], member: &str, template: &str, why: &str) -> Result<Option<String>, BridgeError> {
    let Some((owner, item)) = holder(player, members, template, member)? else { return Ok(None) };
    if same(owner, member) {
        player.bridge.use_item(member, &item, "bg3bot_drink")?;
        return Ok(Some(format!("{member} drinks {} ({why})", short(template))));
    }
    player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
    Ok(Some(format!("{owner} hands {member} {} ({why})", short(template))))
}

/// Lifts what ails one of `members` with what the packs hold; what was done, if anything.
fn cures(player: &Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let wanted = [ANTITOXIN, REMEDY, BASILISK.0, UNCURSE.0];
    let held = player.bridge.items_in_inventories(&members.iter().flat_map(|m| wanted.iter().map(move |t| (*t, m.as_str()))).collect::<Vec<_>>())?;
    let any = |k: usize| held.iter().skip(k).step_by(wanted.len()).any(Option::is_some);
    if !(0..wanted.len()).any(any) {
        return Ok(None);
    }
    for member in members {
        let ails = afflicted(player, member, &[POISONED, AILING[0], AILING[1], STONE_AND_CURSE[0], STONE_AND_CURSE[1]])?;
        let ill = |k: usize| ails.get(k) == Some(&true);
        if ill(0) && any(0) {
            return drunk(player, members, member, ANTITOXIN, "it is poisoned");
        }
        if (ill(0) || ill(1) || ill(2)) && any(1) {
            return drunk(player, members, member, REMEDY, "it is poisoned, blinded or diseased");
        }
        for (k, (template, spell), what) in [(3, BASILISK, "turned to stone"), (4, UNCURSE, "cursed")] {
            // (By another where another holds it: one of stone rubs nothing on itself.)
            let healers: Vec<String> = members.iter().filter(|m| k == 4 || !same(m, member)).cloned().collect();
            if !ill(k) || !any(k - 1) {
                continue;
            }
            let Some((healer, _)) = holder(player, &healers, template, member)? else { continue };
            player.bridge.use_spell(healer, spell, member)?;
            spend(player, healer, template)?;
            return Ok(Some(format!("{healer} uses {} on {member}, who is {what}", short(template))));
        }
    }
    Ok(None)
}

/// Has whoever of `members` knows how lift a book's curse ([`BOOKS_CURSES`]) off one of them, where a slot is left for it; what was done, if anything.
fn uncursed(player: &mut Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = members.iter().flat_map(|m| BOOKS_CURSES.iter().map(move |s| json!({ "query": "HasActiveStatus", "args": [m, s, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let has = |a: &Value| a.pointer("/args/2").and_then(Value::as_i64) == Some(1);
    let Some(cursed) = answers.iter().position(has).and_then(|k| members.get(k / BOOKS_CURSES.len())) else { return Ok(None) };
    let spell = UNCURSE.1;
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let cost = player.combat.costs.of(spell);
    for caster in members {
        if !player.bridge.has_spell(caster, spell)? {
            continue;
        }
        let Some(paid) = budget::payable(player, caster, spell, &cost, 0.0)? else { continue };
        let order = player.combat.costs.ordered(spell, paid.slot);
        player.combat.ledger.charge(caster, &paid, spell);
        player.bridge.use_spell(caster, &order, cursed)?;
        return Ok(Some(format!("{caster} lifts the book's curse off {cursed}")));
    }
    Ok(None)
}

/// Has one of `members` read a scroll whose spell lasts the day, or drink the potion of everlasting vigour; what was
/// done, if anything.
fn lasting(player: &Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    for (template, spell, status) in DAY_SCROLLS {
        let held = player.bridge.items_in_inventories(&members.iter().map(|m| (template, m.as_str())).collect::<Vec<_>>())?;
        for (member, _) in members.iter().zip(held).filter(|(_, item)| item.is_some()) {
            if player.bridge.has_status(member, status)? {
                continue;
            }
            player.bridge.use_spell(member, spell, member)?;
            spend(player, member, template)?;
            return Ok(Some(format!("{member} reads a scroll of {spell} for the day")));
        }
    }
    let strikers: Vec<&String> = members.iter().filter(|m| !tactics::caster(m)).collect();
    for striker in strikers {
        if !player.bridge.has_status(striker, VIGOUR.1)? {
            return drunk(player, members, striker, VIGOUR.0, "its strength stays");
        }
    }
    Ok(None)
}

/// Has the caster of `members` with the least left of its spell slots, most of them spent, drink an angelic potion, its own or handed to it out of another's pack; what was done, if
/// anything. (Shadowheart went into the last battles with every slot spent, and two of them in the Emperor's pack, 2026-12-24.)
fn restored(player: &mut Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let held = player.bridge.items_in_inventories(&members.iter().flat_map(|m| ANGELIC.iter().map(move |t| (*t, m.as_str()))).collect::<Vec<_>>())?;
    if !held.iter().any(Option::is_some) {
        return Ok(None);
    }
    let mut worst: Option<(f64, f64, &String)> = None;
    for member in members {
        let (left, full) = budget::slots(player, member)?;
        if full >= 1.0 && left / full <= SPENT && worst.is_none_or(|(l, f, _)| left / full < l / f) {
            worst = Some((left, full, member));
        }
    }
    let Some((left, full, member)) = worst else { return Ok(None) };
    let why = format!("{left:.0} of its {full:.0} spell slots left: it sleeps two turns and wakes rested");
    for (k, template) in ANGELIC.iter().enumerate() {
        let own = members.iter().position(|m| m == member).is_some_and(|i| held[i * ANGELIC.len() + k].is_some());
        if let Some(done) = drunk(player, members, member, template, &why)? {
            if own {
                player.combat.ledger.restored(member, k == 0);
            }
            return Ok(Some(done));
        }
    }
    Ok(None)
}

/// Has one of `members` read a scroll that calls a helper, where it has called none of the kind since the last long
/// rest; what was done, if anything.
fn helpers(player: &mut Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    for (template, spell, key) in HELPERS {
        if members.iter().any(|m| player.combat.ledger.spent(m, key) > 0) {
            continue;
        }
        let Some((reader, _)) = holder(player, members, template, "")? else { continue };
        if call(player, reader, (template, spell, key))? {
            return Ok(Some(format!("{reader} reads a scroll of {spell}: a helper for the hard fight ahead")));
        }
    }
    Ok(None)
}

/// Has one of `members` who knows the death ward lay it on the next of the party that has none, up to [`WARDED`] of them since the last long rest
/// (the host first: those that follow in the order of the party); what was done, if anything.
fn death_ward(player: &mut Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let (spell, status, key) = DEATH_WARD;
    if members.iter().filter(|m| player.combat.ledger.spent(m, key) > 0).count() >= WARDED {
        return Ok(None);
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    // (The mind flayer who is to lay hold of the crown before the host: the last battle hangs on him.)
    let mut order: Vec<(bool, &String)> = Vec::new();
    for member in members {
        order.push((!player.bridge.has_spell(member, FLAYER)?, member));
    }
    order.sort_by_key(|(after, _)| *after);
    for (_, target) in order {
        if player.combat.ledger.spent(target, key) > 0 || player.bridge.has_status(target, status)? {
            continue;
        }
        for caster in members {
            if !player.bridge.has_spell(caster, spell)? {
                continue;
            }
            let cost = player.combat.costs.of(spell);
            let Some(paid) = budget::payable(player, caster, spell, &cost, 0.5)? else { continue };
            player.combat.ledger.charge(caster, &paid, spell);
            player.bridge.use_spell(caster, spell, target)?;
            player.combat.ledger.spent.entry(guid(target).to_string()).or_default().insert(key.to_string(), 1);
            return Ok(Some(format!("{caster} casts {spell} on {target} before the hard fight ahead")));
        }
        // (Nobody knows it, or can pay for it now: not asked again for the next member.)
        return Ok(None);
    }
    Ok(None)
}

/// Has `reader` read a scroll of theirs that calls a helper (one of [`HELPERS`]), to a free spot beside them; whether there was one.
fn call(player: &mut Player, reader: &str, (template, spell, key): (&str, &str, &str)) -> Result<bool, BridgeError> {
    let Some(here) = player.bridge.position(reader)? else { return Ok(false) };
    for way in 0..CALLED.1 {
        let angle = f64::from(way) * std::f64::consts::TAU / f64::from(CALLED.1);
        let toward = [here[0] + CALLED.0 * angle.cos(), here[1], here[2] + CALLED.0 * angle.sin()];
        let Some(spot) = player.bridge.valid_position(toward, 1.0, reader)?.filter(|p| (p[1] - here[1]).abs() < 1.5 && flat_distance(*p, here) > 1.0) else { continue };
        player.bridge.call("UseSpellAtPosition", &[json!(reader), json!(spell), json!(spot[0]), json!(spot[1]), json!(spot[2]), json!(0)])?;
        spend(player, reader, template)?;
        player.combat.ledger.spent.entry(guid(reader).to_string()).or_default().insert(key.to_string(), 1);
        return Ok(true);
    }
    Ok(false)
}

/// Makes `who` small enough to creep through a hole made for the small, by a scroll of disguise self out of the party's packs: Some(true)
/// once they are, Some(false) while the scroll is handed over and read, None where there is none to read.
pub(crate) fn small(player: &mut Player, members: &[String], who: &str) -> Result<Option<bool>, BridgeError> {
    let (template, spell, status, key) = GNOME;
    if player.bridge.has_status(who, status)? {
        return Ok(Some(true));
    }
    // (Read a moment ago: the shape changes in a moment.)
    if player.combat.ledger.spent(who, key) > 0 {
        return Ok(Some(false));
    }
    let Some((owner, item)) = holder(player, members, template, who)? else { return Ok(None) };
    if same(owner, who) {
        player.bridge.use_spell(who, spell, who)?;
        spend(player, who, template)?;
        player.combat.ledger.spent.entry(guid(who).to_string()).or_default().insert(key.to_string(), 1);
    } else {
        player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(0), json!(0)])?;
    }
    Ok(Some(false))
}

/// Whether the party holds a scroll of Feather Fall.
pub(crate) fn has_feathers(player: &Player, members: &[String]) -> Result<bool, BridgeError> {
    Ok(holder(player, members, FEATHERS.0, "")?.is_some())
}

/// Has whoever holds a scroll of Feather Fall read it for the party about them, before a deep drop: what was done, None once no fall hurts them, or with none to read.
pub(crate) fn feathers(player: &mut Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let (template, spell, status, key) = FEATHERS;
    let Some((reader, _)) = holder(player, members, template, "")? else { return Ok(None) };
    if player.combat.ledger.spent(reader, key) > 0 || player.bridge.has_status(reader, status)? {
        return Ok(None);
    }
    player.bridge.use_spell(reader, spell, reader)?;
    spend(player, reader, template)?;
    player.combat.ledger.spent.entry(guid(reader).to_string()).or_default().insert(key.to_string(), 1);
    Ok(Some(format!("{reader} reads a scroll of Feather Fall for the party")))
}

/// Where `item`, out of `reader`'s own pack, is a scroll that calls a helper, has them read it: whether it was one, and was read. (An
/// objective's: the quasit that takes the party's place in the djinni's lamp, and Shovel, whose scroll the story's own use of an item does not
/// read, 2026-12-22.)
pub(crate) fn read_out(player: &mut Player, reader: &str, item: &str) -> Result<bool, BridgeError> {
    let template = player.bridge.query("GetTemplate", &[json!(item), serde_json::Value::Null])?;
    let template = template.as_ref().and_then(|a| a.get(1)).and_then(serde_json::Value::as_str).unwrap_or_default();
    match HELPERS.iter().chain([&SHOVEL]).find(|(of, ..)| same(of, template)) {
        Some(helper) => call(player, reader, *helper),
        None => Ok(false),
    }
}

/// Out of a fight: the next thing the packs' potions and scrolls are good for (see the module's notes); `hard` where
/// a hard fight is ahead. What was done, if anything.
pub(crate) fn days(player: &mut Player, members: &[String], hard: bool) -> Result<Option<String>, BridgeError> {
    if let Some(done) = cures(player, members)? {
        return Ok(Some(done));
    }
    if let Some(done) = uncursed(player, members)? {
        return Ok(Some(done));
    }
    if let Some(done) = lasting(player, members)? {
        return Ok(Some(done));
    }
    if let Some(done) = restored(player, members)? {
        return Ok(Some(done));
    }
    if hard {
        if let Some(done) = death_ward(player, members)? {
            return Ok(Some(done));
        }
        return helpers(player, members);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_used_out_of_a_fight_is_named_whole() {
        let all = templates();
        for t in &all {
            assert_eq!(short(t).len() + 37, t.len(), "{t}");
        }
        let set: std::collections::BTreeSet<&&str> = all.iter().collect();
        assert_eq!(set.len(), all.len(), "nothing twice");
        assert_eq!(short(ANGELIC[0]), "ALCH_Solution_Potion_Rest_Greater", "the slumber, a long rest's worth, first");
        assert!(HELPERS.iter().all(|(t, spell, key)| t.starts_with("LOOT_SCROLL_") && spell.starts_with("Target_") && key.starts_with("kit:")));
    }
}
