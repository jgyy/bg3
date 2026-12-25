//! The elixirs: drunk out of a fight, one a member (each lasts until the next long rest, and a second takes the place
//! of the first: they share the game's `ALCH_ELIXIR` stack). Every elixir the game holds is here but the tadpole's
//! (it only weakens its drinker's saving throws), best first for whom it suits:
//! - who fights with weapons: a cloud giant's strength, a hill giant's (a giant's only for one weaker than it makes),
//!   bloodlust, heroism, the colossus, viciousness;
//! - the casters: battlemage's power, arcane cultivation (a spell slot more, the higher the better), heroism, peerless
//!   focus, barkskin;
//! - whoever is left with none of those: vigilance, guileful movement, a resistance, see invisibility, darkvision.

use serde_json::{json, Value};

use super::super::tactics;
use super::short;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::play::Player;

/// An elixir: its template, the status it gives, whom it suits, and the strength it gives (a giant's: drunk only by one
/// weaker than that).
struct Elixir {
    /// the elixir's template
    template: &'static str,
    /// the status it gives (until the next long rest)
    status: &'static str,
    /// whether one who fights with weapons drinks it
    striker: bool,
    /// whether a caster drinks it
    caster: bool,
    /// the strength it gives, if it is a giant's
    strength: Option<i64>,
}

/// An elixir for those who fight with weapons (`striker`), the casters (`caster`), or both.
const fn elixir(template: &'static str, status: &'static str, striker: bool, caster: bool) -> Elixir {
    Elixir { template, status, striker, caster, strength: None }
}

/// A giant's elixir: its drinker's strength is `strength` at the least.
const fn giant(template: &'static str, status: &'static str, strength: i64) -> Elixir {
    Elixir { template, status, striker: true, caster: false, strength: Some(strength) }
}

/// The elixirs, best first. (Not the colossus's: its drinker is a size larger until the next long rest, and what a player opens standing close by does not open for one so large. Of the
/// twelve chests and barrels tried in the minutes after Karlach drank it five stayed shut, of the thirty-nine before it two, 2026-12-25.)
const ELIXIRS: [Elixir; 22] = [
    giant("CONS_Potion_Cloud_Giant_Strength_e6490cc8-7f81-4aac-95e8-a58ce5e88a31", "POTION_OF_STRENGTH_CLOUD_GIANT", 27),
    giant("CONS_Potion_Hill_Giant_Strength_c69fb092-2f4f-4688-82b6-7d92405626b1", "POTION_OF_STRENGTH_HILL_GIANT", 21),
    elixir("ALCH_Solution_Elixir_Bloodlust_45a775f8-2cf9-440d-b9eb-4ee5f17efca8", "ALCH_ELIXIR_BLOODLUST", true, false),
    elixir("ALCH_Solution_Elixir_ArcaneAcuity_7d1699d9-c3fa-4761-9718-28230f78420b", "ALCH_ELIXIR_ARCANE_ACUITY", false, true),
    elixir("ALCH_Solution_Elixir_Meditation_Supreme_4f17f210-9cde-4dad-80b5-fc4f9ddb1e1f", "ALCH_ELIXIR_MEDITATION_SUPREME", false, true),
    elixir("ALCH_Solution_Elixir_Meditation_Superior_fb16d5a8-866f-4c17-9591-0df1372b49c9", "ALCH_ELIXIR_MEDITATION_SUPERIOR", false, true),
    // (Ten hit points over its own and a bless until the next long rest.)
    elixir("CONS_Potion_Heroism_A_bb27cc17-5af9-4d53-818b-3e620f3f59f2", "POTION_OF_HEROISM", true, true),
    elixir("ALCH_Solution_Elixir_Criticals_44cd95a7-4791-4ace-bea0-a5ca4421171b", "ALCH_ELIXIR_CRITICALS", true, false),
    elixir("ALCH_Solution_Elixir_Meditation_Greater_8c7656f5-507a-4cee-8e15-320c968539f0", "ALCH_ELIXIR_MEDITATION_GREATER", false, true),
    elixir("ALCH_Solution_Elixir_Meditation_6f328fc5-6f54-4aad-959d-0825290a2763", "ALCH_ELIXIR_MEDITATION", false, true),
    elixir("ALCH_Solution_Elixir_Concentration_45cdcf69-bfd2-4311-a883-3f3631ab3959", "ALCH_ELIXIR_CONCENTRATION", false, true),
    elixir("ALCH_Soultion_Elixir_Barkskin_cc1a8802-675a-426b-a791-ec1d5a5b6328", "ALCH_ELIXIR_BARKSKIN", false, true),
    elixir("ALCH_Solution_Elixir_Alertness_17066367-7b64-402e-951d-9dcc1407c278", "ALCH_ELIXIR_ALERTNESS", true, true),
    // (Guileful movement: nothing holds, slows or snares its drinker.)
    elixir("ALCH_Solution_Elixir_Freedom_b8a2f9e4-3b5e-4418-af05-5ca3cd40dd71", "ALCH_ELIXIR_FREEDOM", true, true),
    elixir("CONS_Potion_Fire_Resistance_2608c096-a0f5-4172-ad04-c1b170e10d95", "POTION_OF_RESISTANCE_FIRE", true, true),
    elixir("CONS_Potion_Necrotic_Resistance_f3c0aefb-a399-42c6-8d85-7fdceb6d18f5", "POTION_OF_RESISTANCE_NECROTIC", true, true),
    elixir("CONS_Potion_Psychic_Resistance_164ac6f3-8f93-4d74-9f72-e7c49723dedb", "POTION_OF_RESISTANCE_PSYCHIC", true, true),
    elixir("CONS_Potion_Lightning_Resistance_05257244-ab59-4eab-9745-d1fea7b8cd10", "POTION_OF_RESISTANCE_LIGHTNING", true, true),
    elixir("CONS_Potion_Poison_Resistance_ae28b14c-0881-45fe-8237-9fcb1c951d3d", "POTION_OF_RESISTANCE_POISON", true, true),
    elixir("CONS_Potion_Acid_Resistance_491921dd-5c64-45da-a150-7ff7030705f7", "POTION_OF_RESISTANCE_ACID", true, true),
    elixir("ALCH_Solution_Elixir_SeeInvisible_d106106a-3905-4acb-a24a-764940b61d9c", "ALCH_ELIXIR_SEE_INVISIBILITY", true, true),
    elixir("ALCH_Solution_Elixir_Darkvision_0f2ccca6-3ce8-4271-aec0-820f6581c551", "ALCH_ELIXIR_DARKVISION", true, true),
];

/// The elixirs bought for the day, and how many of each: the first of the list, one of each, and two of a giant's (the hag sells
/// three of the hill giant's at her stall after every night, and the party has two who strike).
pub(super) fn shopping() -> Vec<(&'static str, i64)> {
    ELIXIRS[..8].iter().map(|e| (e.template, if e.strength.is_some() { 2 } else { 1 })).collect()
}

/// The templates of all of them.
pub(super) fn templates() -> Vec<&'static str> {
    ELIXIRS.iter().map(|e| e.template).collect()
}

/// Out of a fight: one party member without an elixir drinks the best that suits it from its own pack, or is handed
/// one from another's (drunk at the next look); what was done, if anything.
pub(crate) fn elixirs(player: &Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = members.iter().flat_map(|m| ELIXIRS.iter().map(move |e| json!({ "query": "HasActiveStatus", "args": [m, e.status, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let on = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    let without: Vec<usize> = (0..members.len()).filter(|i| !(0..ELIXIRS.len()).any(|k| on(i * ELIXIRS.len() + k))).collect();
    if without.is_empty() {
        return Ok(None);
    }
    let asked: Vec<(&str, &str)> = members.iter().flat_map(|m| ELIXIRS.iter().map(move |e| (e.template, m.as_str()))).collect();
    let held = player.bridge.items_in_inventories(&asked)?;
    let n = ELIXIRS.len();
    if !held.iter().any(Option::is_some) {
        return Ok(None);
    }
    for i in without {
        let member = &members[i];
        let striker = !tactics::caster(member);
        let strength = player.bridge.query("GetAbility", &[json!(member), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
        for (k, elixir) in ELIXIRS.iter().enumerate().filter(|(_, e)| suits(e, striker, strength)) {
            if let Some(item) = &held[i * n + k] {
                player.bridge.use_item(member, item, "bg3bot_elixir")?;
                return Ok(Some(format!("{member} drinks {}", short(elixir.template))));
            }
            let other = (0..members.len()).filter(|o| *o != i && !same(&members[*o], member)).find_map(|o| held[o * n + k].as_ref());
            if let Some(item) = other {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
                return Ok(Some(format!("{member} is handed {}", short(elixir.template))));
            }
        }
    }
    Ok(None)
}

/// Whether `elixir` suits one who fights with weapons (`striker`) or a caster, of this `strength`.
fn suits(elixir: &Elixir, striker: bool, strength: i64) -> bool {
    (if striker { elixir.striker } else { elixir.caster }) && elixir.strength.is_none_or(|s| s > strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_elixir_suits_someone() {
        for e in &ELIXIRS {
            assert!(e.striker || e.caster, "{}", e.template);
            assert_eq!(short(e.template).len() + 37, e.template.len(), "{}", e.template);
            assert!(!e.template.contains("Tadpole"), "the tadpole's elixir only weakens its drinker");
        }
        let statuses: std::collections::BTreeSet<&str> = ELIXIRS.iter().map(|e| e.status).collect();
        assert_eq!(statuses.len(), ELIXIRS.len(), "no elixir twice");
        let first = |striker: bool, strength: i64| ELIXIRS.iter().find(|e| suits(e, striker, strength)).map(|e| short(e.template));
        assert_eq!(first(true, 16), Some("CONS_Potion_Cloud_Giant_Strength"));
        assert_eq!(first(true, 21), Some("CONS_Potion_Cloud_Giant_Strength"), "a hill giant's strength is nothing to one as strong");
        assert_eq!(first(true, 27), Some("ALCH_Solution_Elixir_Bloodlust"), "nor a cloud giant's");
        assert_eq!(first(false, 8), Some("ALCH_Solution_Elixir_ArcaneAcuity"));
        assert!(ELIXIRS.iter().filter(|e| e.template.contains("Resistance")).all(|e| e.striker && e.caster), "a resistance for whoever has nothing better");
    }
}
