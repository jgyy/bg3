//! Gale's hunger for magic (the game calls it Arcane Hunger), and how he is fed.
//!
//! Now and then he asks for a magic artefact to consume, and a Gale refused over and over leaves the party for good. While he hungers the host
//! speaks to him, whether he asks or not ([`feed_the_hungry`]), and the game opens its window for the gift ([`feed`]): one uncommon artefact
//! out of the packs or the camp's chest (never rarer gear; one somebody wears only where no other is to be had, and only a cheap one) is picked
//! and given, as a player picks it there, and the window is closed. With nothing to give he is told to wait in camp, and another walks in his place.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::party::party;
use super::story::{host, walkthrough, NULL_GUID};
use super::{Player, Step};
use crate::bridge::osi::same;
use crate::bridge::ui::{Held, Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.hunger");

/// The tag of what Gale may be given to consume.
const ARTEFACT: &str = "ORI_GALE_CONSUMABLEARTEFACT_7b96246c-54ba-43ea-b01d-4e0b20ad35f1";
/// How long after a gift the window for it is closed rather than given from again (one artefact a time: the story
/// hands back all of them when more than one was given).
const FED: Duration = Duration::from_secs(30);
/// How long the gift's window is given to list what may go, and at the longest, before it is closed on nothing.
const FILLS: (Duration, Duration) = (Duration::from_secs(3), Duration::from_secs(8));
/// How long the window is given to go by itself once the gift is given.
const GOES: Duration = Duration::from_secs(3);
/// How long a click on an artefact is given to pick it before it is clicked again, and how long it is tried after the window came up.
const PICKS: (Duration, Duration) = (Duration::from_millis(900), Duration::from_secs(12));

/// The only things Gale is given: the uncommon artefacts, by their template's name. He is tagged to eat many more,
/// rarer gear among them (the Blood of Lathander of the first act too), and none of that is his.
const MEALS: [&str; 92] = [
    "ARM_Barbarian_Magic",
    "ARM_ChainShirt_Justiciar_Magic",
    "ARM_Cloth_B_2",
    "ARM_Gloves_Barbarian_Magic",
    "ARM_Shar_Crown_B_Broken_Magic",
    "CHA_CompassSpear",
    "CHA_OutpostJewelry",
    "CRE_MAG_Githborn_Amulet",
    "DEC_Ketheric_Armor_Mask_Scrap_A_Magic",
    "DEN_Apprentice_DaggerOfShar",
    "DEN_BearRerward_Amulet",
    "DEN_CapturedGoblin_MurderDagger",
    "EQ_HAG_Phylactery",
    "GOB_DrowCommander_Mace",
    "GOB_Torturer_Spear",
    "HAG_HagLair_EyeballNecklace",
    "HAG_HagsRing",
    "LOOT_ARM_HalfPlate_EndGame_Footwear",
    "MAG_Bard_HealingBardicInspiration_Hat",
    "MAG_Bard_TempHP_Armor",
    "MAG_ChargedLightning_LightningBlast_Amulet",
    "MAG_ChargedLightning_Resistance_Ring",
    "MAG_ChargedLightning_StaticDischarge_Shield",
    "MAG_ChargedLightning_TempHP_Circlet",
    "MAG_Dawn_Morningstar",
    "MAG_Fire_ApplyBurningOnFireDamage_Gloves",
    "MAG_Fire_IncreasePiercingDamageToBurning_HandCrossbow",
    "MAG_Fire_IncreaseSlashingDamageToBurning_Handaxe",
    "MAG_Fire_Ring_IncreasedDamage",
    "MAG_Githborn_Telekinetic_HeavyCrossbow",
    "MAG_Healer_DisengageOnHeal_ChainShirt",
    "MAG_Healer_TempHPOnHeal_Boots",
    "MAG_LowHP_CounterOnDamage_ChainShirt",
    "MAG_LowHP_IgnoreAttackOfOpportunity_Amulet",
    "MAG_LowHP_IncreaseSpeed_Boots",
    "MAG_LowHP_IncreasedSpellDamage_Amulet",
    "MAG_LowHP_ResistanceFire_Gloves",
    "MAG_LowHP_TemporaryHP_Shield",
    "MAG_Mobility_ExplosionOnJump_Maul",
    "MAG_Mobility_JumpOnDash_Gloves",
    "MAG_Mobility_LowHP_Momentum_Ring",
    "MAG_Mobility_MomentumOnAttack_Scimitar",
    "MAG_Mobility_SprintForMomentum_ChainShirt",
    "MAG_Monk_Magic_Armor",
    "MAG_OfRupture_Rapier",
    "MAG_Paladin_LayOnHandsSupport_Gloves",
    "MAG_Paladin_MomentumOnConcentration_Boots",
    "MAG_Paladin_SmiteSpellsSupport_Helmet",
    "MAG_Poison_Greatclub",
    "MAG_Revitalizing_Warpick",
    "MAG_Spellbreaker_Battleaxe",
    "UND_FairyRings_AntiCharmHelmet",
    "UND_StrengthChair_Leg",
    "UNI_ARM_MartyrAmulet",
    "UNI_ARM_OfArchery_Gloves",
    "UNI_Bow_SpellslotRecharge",
    "UNI_DEN_Arabella_Locket",
    "UNI_DEN_HarpyMeal_NestRing",
    "UNI_DEN_RaidingParty_GoblinCaptain_Gloves",
    "UNI_DEN_TieflingLeader_HellridersPride",
    "UNI_DoomHammer",
    "UNI_FOR_OgresForHire_HeadbandOfIntellect",
    "UNI_FOR_SpiderQueen_Robe",
    "UNI_FOR_SpiderstepShoes",
    "UNI_GOB_DrowCommander_Amulet",
    "UNI_GOB_SeluneAmulet",
    "UNI_MassHealRing",
    "UNI_PLA_WPN_SwordOfJustice",
    "UNI_PLA_ZhentCave_Gloves",
    "UNI_RepeatStaff",
    "UNI_RobeOfSummer",
    "UNI_UND_DuergarBlacksmithHammer",
    "UNI_UND_DuergarRaft_GruesomeHammer",
    "UNI_UND_DuergarRaft_PestKillerAxe",
    "UNI_UND_Duergar_ShortswordOfFirstBlood",
    "UNI_UND_Minotaur_BeltAmulet",
    "UNI_UND_Myco_Alchemist_HealerGloves",
    "UNI_UND_SocietyOfBrilliance_DarkvisionRing",
    "UNI_UND_SocietyOfBrilliance_MagicMissileNecklace",
    "UNI_UND_SocietyOfBrilliance_PullingRing",
    "UNI_UND_Tower_BootsFeatherFall",
    "UNI_UND_Tower_RingArcana",
    "UNI_UND_Tower_RingOfLight",
    "UNI_UND_Tower_StaffBlessMystra",
    "UNI_UND_WPN_SwordOfScreams",
    "WPN_GOB_PainPriest_Dagger",
    "WPN_GOB_PainPriest_Handaxe",
    "WPN_GOB_PainPriest_Scourge",
    "WPN_GTY_Greatsword_A_LowHP_IncreasedDamagePsychic",
    "WPN_GTY_HeavyCrossbow_A_LowHP_IncreasedDamagePsychic",
    "WPN_GTY_Longsword_A_LowHP_IncreasedDamagePsychic",
    "WPN_GTY_Shortsword_A_LowHP_IncreasedDamagePsychic",
];

/// Up to what worth in gold a thing is taken off whoever wears it to be given to Gale, where no other is spare. (The goblin captain's gloves, worth 90 and a hindrance to whoever has not
/// the Absolute's brand, stayed on Shadowheart while Gale was denied and sent to the camp: "arcane hunger issue again, fix it or replace party member", the user, 2026-12-24.)
const OFF_A_WEARER: i64 = 150;

/// Whether the thing of the template `named` (a template's name, with its identifier) may be given to Gale.
pub(crate) fn a_meal(named: &str) -> bool {
    let template = named.rsplit_once('_').map_or(named, |(name, id)| if id.len() == 36 { name } else { named });
    MEALS.contains(&template)
}

/// An artefact that Gale may be given.
struct Meal {
    /// its place among the things looked at
    at: usize,
    /// the item
    item: String,
    /// whether somebody wears it or holds it
    held: bool,
    /// what it is worth, in gold
    worth: i64,
}

/// Which of `meals` is given: the one worth least that nobody wears or holds, else the one worth least of what somebody does, where that is no more than [`OFF_A_WEARER`].
fn choice(meals: Vec<Meal>) -> Option<Meal> {
    meals.into_iter().filter(|meal| !meal.held || meal.worth <= OFF_A_WEARER).min_by_key(|meal| (meal.held, meal.worth))
}

/// Which of `carried` are artefacts Gale may be given, each with whether it is held in hand or worn.
fn meals(player: &Player, carried: &[String]) -> Result<Vec<Meal>, BridgeError> {
    let asks: Vec<Value> = carried
        .iter()
        .flat_map(|item| {
            [
                json!({ "query": "IsTagged", "args": [item, ARTEFACT, null] }),
                json!({ "query": "IsEquipped", "args": [item, null] }),
                json!({ "query": "GetTemplate", "args": [item, null] }),
                json!({ "query": "ItemGetGoldValue", "args": [item, null] }),
            ]
        })
        .collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let arg = |k: usize, at: usize| answers.get(k).and_then(|a| a.pointer(&format!("/args/{at}")));
    let yes = |k: usize, at: usize| arg(k, at).and_then(Value::as_i64) == Some(1);
    let fits = |i: usize| yes(4 * i, 2) && arg(4 * i + 2, 1).and_then(Value::as_str).is_some_and(a_meal);
    let worth = |i: usize| arg(4 * i + 3, 1).and_then(Value::as_i64).unwrap_or(i64::MAX);
    Ok(carried.iter().enumerate().filter(|(i, _)| fits(*i)).map(|(i, item)| Meal { at: i, item: item.clone(), held: yes(4 * i + 1, 1), worth: worth(i) }).collect())
}

/// Takes an artefact Gale may be given to the host's hand, out of a companion's pack or, in camp, out of the camp's chest, or off whoever wears a cheap one
/// (see [`choice`]); None when none is to be had (or one was taken to hand a moment ago, and the window has yet to list it).
fn ready_artefact(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.readied.is_some_and(|t| t.elapsed() < FED) {
        return Ok(None);
    }
    let Some((holder, Meal { item, held, worth, .. })) = best_meal(player, host)? else { return Ok(None) };
    if held {
        log_info!(LOG, "nothing else is spare for Gale: {holder} takes off {item}, worth {worth} gold");
        player.bridge.call("Unequip", &[json!(holder), json!(item)])?;
    }
    if !same(&holder, host) {
        log_info!(LOG, "{item} is taken to hand out of {holder}, to be given");
        player.bridge.call("ToInventory", &[json!(item), json!(host), json!(1), json!(0), json!(0)])?;
    }
    player.story.readied = Some(Instant::now());
    Ok(Some(Step::Acted("took an artefact to hand".into())))
}

/// The best thing in the [`larders`] to be given to Gale, and who has it (see [`choice`]).
fn best_meal(player: &mut Player, host: &str) -> Result<Option<(String, Meal)>, BridgeError> {
    let mut found: Vec<(String, Meal)> = Vec::new();
    for holder in larders(player, host)? {
        let carried = player.bridge.inventory(&holder)?;
        found.extend(choice(meals(player, &carried)?).map(|meal| (holder, meal)));
    }
    Ok(found.into_iter().min_by_key(|(_, meal)| (meal.held, meal.worth)))
}

/// Where a meal for Gale may lie: the party's packs, and in camp its chest. (What nobody wears is laid in the chest at every night's stowing: the Spider
/// Queen's robe lay there while he was told there was nothing for him, 2026-12-23.)
fn larders(player: &mut Player, host: &str) -> Result<Vec<String>, BridgeError> {
    let mut out = party(player)?;
    if player.state.in_camp(host) {
        out.extend(player.pack.chest.clone());
    }
    Ok(out)
}

/// A cell of the gift's window.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    /// where it is on the screen
    at: Option<[f64; 2]>,
    /// whether it is the one picked in its list (each owner's things are a list of their own)
    picked: bool,
    /// the item it holds
    item: String,
}

/// The cells of the gift's `window` that hold something, as their data tells (`held`), each under the name the game gives it. (The list's own items around them have
/// no name, and what has none is left out of the tree the bot reads: looked for by their kind there was never a cell in the window, and Gale was denied a second
/// time so, 2026-12-23 17:26.)
fn cells(window: &Node, held: &HashMap<i64, Held>) -> Vec<Cell> {
    let mut out = Vec::new();
    for list in window.all_named("Inventory") {
        for (nth, cell) in list.all_named("CellRoot").into_iter().enumerate() {
            if let Some(item) = held.get(&cell.id).map(|h| h.item.clone()).filter(|item| !item.is_empty()) {
                out.push(Cell { at: cell.centre(), picked: list.selected == Some(nth as i64), item });
            }
        }
    }
    out
}

/// The window in which a party member is given something out of the packs (Gale, a magic artefact to consume): the first artefact in it that may
/// go and nobody holds in hand is picked and given, then the window is closed; with nothing to give it is closed after a moment. The step, or None when
/// no such window is up.
///
/// (Each cell is asked what it holds. The window lists each owner's things apart, in the order a trader's are sorted, and fills a moment after it is up;
/// the bot counted places in the host's pack instead, looked once, and closed the window on "nothing to give" every time the logs tell of, Arabella's
/// locket in the host's pack, 2026-12-23: "help to either resolve arcane hunger or change teammates", the user.)
pub fn feed(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(window) = screen.widget("Donate") else {
        player.story.hunger.window = None;
        return Ok(None);
    };
    let click = |player: &Player, name: &str| -> Result<bool, BridgeError> {
        let Some(button) = window.walk().into_iter().find(|n| n.name == name && n.is_button()) else { return Ok(false) };
        player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
        Ok(true)
    };
    if let Some(fed) = player.story.fed.filter(|t| t.elapsed() < FED) {
        // (The gift closes the window itself: closed by the bot before that, it would be closed on nothing.)
        if fed.elapsed() < GOES {
            return Ok(Some(Step::Waited("the gift is given".into())));
        }
        click(player, "CloseBtn")?;
        return Ok(Some(Step::Acted("closed the gift's window".into())));
    }
    let Some(host) = host(player)? else { return Ok(Some(Step::Waited("the gift's window is up".into()))) };
    let since = *player.story.hunger.window.get_or_insert_with(Instant::now);
    let cells = cells(window, &player.bridge.cells_held()?);
    let listed: Vec<String> = cells.iter().map(|c| c.item.clone()).collect();
    let spare = choice(meals(player, &listed)?).filter(|meal| !meal.held);
    let offered = spare.is_some();
    if let Some(cell) = spare.and_then(|meal| cells.into_iter().nth(meal.at)) {
        if !cell.picked {
            // (By the mouse, as a player picks it: the window lets go at once of whatever is picked in a list the mouse is not over.)
            if let Some([x, y]) = cell.at.filter(|_| since.elapsed() < PICKS.1) {
                if player.story.hunger.clicked.is_some_and(|t| t.elapsed() < PICKS.0) {
                    return Ok(Some(Step::Waited("the gift is being picked".into())));
                }
                player.story.hunger.clicked = Some(Instant::now());
                let scale = super::trade::screen_scale(player, screen)?;
                let dot = |x: f64, y: f64| [(x * scale).round() as i64, (y * scale).round() as i64];
                log_info!(LOG, "{} lies in the gift's window at [{x:.0}, {y:.0}]: picked", cell.item);
                player.bridge.input(&json!([{ "move": dot(x - 8.0, y - 8.0) }, { "wait": 2 }, { "move": dot(x, y) }, { "wait": 2 }, { "click": dot(x, y) }]))?;
                return Ok(Some(Step::Acted("picked an artefact to give".into())));
            }
        } else if click(player, "DonateBtn")? {
            log_info!(LOG, "giving {} to be consumed", cell.item);
            player.story.hunger.barred = false;
            player.story.fed = Some(Instant::now());
            return Ok(Some(Step::Acted("gave an artefact".into())));
        }
    } else if let Some(step) = ready_artefact(player, &host)? {
        return Ok(Some(step));
    }
    // (The list fills a moment after the window is up, and what was just taken to hand comes into it then.)
    let readied = player.story.readied.is_some_and(|t| t.elapsed() < FILLS.0);
    let given = match () {
        () if offered => PICKS.1,
        () if listed.is_empty() || readied => FILLS.1,
        () => FILLS.0,
    };
    if since.elapsed() < given {
        return Ok(Some(Step::Waited("the gift is being picked".into())));
    }
    log_warning!(LOG, "nothing is given ({} artefacts in the window: {}): closing it", listed.len(), listed.join(", "));
    note(player, "gift");
    player.story.hunger.barred = true;
    if last_denial(player)? {
        log_warning!(LOG, "closed on nothing a third time, the window would cost the party Gale for good: a save is loaded instead");
        player.reload = true;
        return Ok(Some(Step::Acted("Gale is not denied a third time".into())));
    }
    player.story.fed = Some(Instant::now());
    // (The talk goes on with the same offer, and "a suitable artefact" would bring the window up again, to be closed on nothing again.)
    player.story.errand = Some(PUT_OFF);
    player.story.hunger.wishes = Some(PUT_OFF);
    click(player, "CloseBtn")?;
    Ok(Some(Step::Acted("closed the gift's window".into())))
}

/// Writes the screen down as it stands, for a window that could not be worked (`what` it was for) to be learnt from.
pub(crate) fn note(player: &Player, what: &str) {
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return };
    let Ok(tree) = player.bridge.post("/ui/tree", &json!({ "all": true })) else { return };
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let file = dir.join(format!("{what}-{at}.json"));
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, tree.to_string()).is_ok() {
        log_info!(LOG, "the window of the {what} as it stands is written to {}", file.display());
    }
}

/// Whether he was denied twice in this game: the next one is the last.
fn last_denial(player: &Player) -> Result<bool, BridgeError> {
    for flag in DENIED {
        if !player.bridge.flag(flag, NULL_GUID)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The statuses of Gale's hunger for magic (the game calls it Arcane Hunger), the mildest first. The story counts the
/// artefacts he is owed (`ORI_Gale_MagicItemNeed` in `GLO_Origin_Gale_Death_PostEA.txt`) and lays the status of that number
/// on him: his constitution saves rolled twice for the worse, then every attack and save, then half his walk gone as well.
const HUNGER: [&str; 3] = ["ORI_GALE_BOMB1", "ORI_GALE_BOMB2", "ORI_GALE_BOMB3"];
/// What the story sets each time he is denied: the window closed on nothing is a denial as good as a "no", and at the third he says "I shall have to
/// seek my own salvation. Elsewhere." and is gone for good (`Gale_InParty2`: he went so at 14:10:03 on 2026-12-23, after three windows closed on nothing
/// within four minutes: "revert save, party member cannot leave for good", the user). To be left in camp is none.
const DENIED: [&str; 2] = ["ORI_Gale_Event_DeniedMagicItemOnce_c5b5bce1-0342-7eb0-f185-dc736ea565c4", "ddd52028-42a3-51d7-7181-5ea35aaa129c"];
/// What is said to a hungry Gale: the answer that brings up the gift, and the gift itself.
const FEEDING: &[&str] = &["magical artefact you'll be interested in", "give gale a magic artefact"];
/// What is said where the gift's window was closed on nothing, and he asks again in the same talk.
const PUT_OFF: &[&str] = &["you must be patient, gale", "when i'm ready, and not before"];
/// What is said to a Gale nothing can be given: he waits in camp, and the camp is asked for another to walk in his place.
/// (And what he is told when he asks whether that is meant: "never mind" kept him, and he was asked again and again, 2026-12-17.)
const BENCHING: &[&str] = &["remain in the camp", "travel together again"];
/// How often Gale is looked at for his hunger.
const HUNGER_LOOK: Duration = Duration::from_secs(40);
/// How often in camp, where the party stays a minute at a time.
const CAMP_LOOK: Duration = Duration::from_secs(8);
/// How long a talk asked of him in camp is given to begin before the camp's other errands go on.
const BEGINS: Duration = Duration::from_secs(4);
/// How many talks in a row are asked of him for it before he is let be for a while (nothing came of them).
const HUNGER_TALKS: u32 = 3;
/// How long he is let be then.
const HUNGER_REST: Duration = Duration::from_secs(30 * 60);
/// How far from him the host may ask him to talk where no walk leads nearer, in metres.
const HUNGER_REACH: f64 = 4.5;

/// How far from a host in camp he stands at the most to be in it too, in metres.
const CAMP_WIDE: f64 = 80.0;

/// What is kept of Gale's hunger.
#[derive(Debug, Clone, Default)]
pub struct Hunger {
    /// when he was last looked at
    looked: Option<Instant>,
    /// how many talks in a row were asked of him for it, and when the last was
    talks: (u32, Option<Instant>),
    /// the answers the talk asked of him looks for (taken back from the story's errand at the next look)
    wishes: Option<&'static [&'static str]>,
    /// when it was last said that the talks asked of him for it came to nothing
    told: Option<Instant>,
    /// since when the gift's window is up
    window: Option<Instant>,
    /// when an artefact was last clicked in it
    clicked: Option<Instant>,
    /// whether the window was last closed on nothing: he is not offered a gift again in this run, but told to wait in camp
    barred: bool,
}

/// The stage of the hunger, given which of its statuses are on him: the worst (None: he does not hunger).
fn hunger_stage(active: [bool; 3]) -> Option<usize> {
    active.iter().rposition(|on| *on).map(|at| at + 1)
}

/// Sees to Gale's hunger without waiting for him to ask: while one of its statuses is on him, the host walks up to him and
/// speaks to him, and gives him a spare artefact through the talk's window for the gift ([`feed`]); with nothing spare to
/// give, he is told to wait in camp, where the party asks another along. (He
/// asks by himself only now and then, and walked about hungry for hours with artefacts to spare in the host's pack.) The
/// step, or None when there is nothing to do about it now.
pub fn feed_the_hungry(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let every = if player.state.in_camp(host) { CAMP_LOOK } else { HUNGER_LOOK };
    if player.state.in_combat() || player.state.in_dialog() || player.story.hunger.looked.is_some_and(|t| t.elapsed() < every) {
        return Ok(None);
    }
    player.story.hunger.looked = Some(Instant::now());
    // (Nor while the host lies down or dead, who cannot walk to him: the walk was ordered fifty times a minute, and the scroll that raises the
    // host was never read, 2026-12-18.)
    if player.bridge.hitpoints(host)?.is_none_or(|hp| hp <= 0) || player.bridge.is("IsDead", host)? {
        return Ok(None);
    }
    // (The talk asked at the last look is over by now, whatever came of it: its wishes are no other talk's.)
    if let Some(wished) = player.story.hunger.wishes.take() {
        if player.story.errand == Some(wished) {
            player.story.errand = None;
        }
    }
    // (Fed a moment ago: a window that comes up now is closed on nothing, and that is a denial.)
    if player.story.fed.is_some_and(|t| t.elapsed() < FED) {
        return Ok(None);
    }
    let gale = walkthrough::GALE;
    // (One left in camp is fed there too, in passing: his hunger grows on, whoever walks with the host. Whether he is there is told by how far off he
    // stands: the events that tell it are not told again to a bot started since.)
    let along = player.bridge.in_party(gale)?;
    let there = along || (player.state.in_camp(host) && player.bridge.distance(gale, host)?.is_some_and(|d| d < CAMP_WIDE));
    if same(gale, host) || !there || player.bridge.is("IsDead", gale)? {
        return Ok(None);
    }
    let asks: Vec<Value> = HUNGER.iter().map(|status| json!({ "query": "HasActiveStatus", "args": [gale, status, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let on = |at: usize| answers.get(at).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    let Some(stage) = hunger_stage([on(0), on(1), on(2)]) else {
        player.story.hunger.talks = (0, None);
        return Ok(None);
    };
    let (talks, last) = player.story.hunger.talks;
    if talks >= HUNGER_TALKS {
        if last.is_some_and(|t| t.elapsed() < HUNGER_REST) {
            if player.story.hunger.told.is_none_or(|t| t.elapsed() >= HUNGER_REST) {
                player.story.hunger.told = Some(Instant::now());
                log_warning!(LOG, "Gale hungers for magic (stage {stage}) and {talks} talks with him came to nothing: he is let be for {} minutes, then asked again", HUNGER_REST.as_secs() / 60);
            }
            return Ok(None);
        }
        player.story.hunger.talks = (0, None);
    }
    let spare = !player.story.hunger.barred && best_meal(player, host)?.is_some();
    if !spare && !along {
        return Ok(None);
    }
    // (With nothing to give him, he is left in camp whatever the stage, and another asked along in his place: the user's wish, 2026-12-17,
    // when he walked hungry for an hour, his saves rolled twice for the worse.)
    // (Not benched, at the first stage, where the party cannot go to camp for another in his place: the burning inn's rescue goes on with three, and a
    // fourth is asked along when it is over.)
    if !spare && stage < 2 && player.story.holding_inn.0 {
        return Ok(None);
    }
    let wishes = if spare { FEEDING } else { BENCHING };
    // (Another errand's talk is not talked over.)
    if player.story.errand.is_some() {
        return Ok(None);
    }
    if !super::story::travel::walk_up(player, host, gale, super::story::TALK_NEAR, HUNGER_REACH, "Gale's hunger")? {
        // (Looked at again at once: the walk up is ordered a stretch at a time.)
        player.story.hunger.looked = None;
        return Ok(Some(Step::Acted("walking up to Gale".into())));
    }
    if spare {
        log_info!(LOG, "Gale hungers for magic (stage {stage}): the host speaks to him and gives him an artefact the party can spare");
    } else {
        log_warning!(LOG, "Gale hungers for magic (stage {stage}) and the party carries nothing he may be given: he is told to wait in camp, and another is asked along there");
    }
    player.story.errand = Some(wishes);
    player.story.hunger.wishes = Some(wishes);
    player.story.hunger.talks = (talks + 1, Some(Instant::now()));
    player.bridge.talk(gale, host)?;
    Ok(Some(Step::Acted("spoke to Gale about his hunger".into())))
}

/// Feeds a hungry Gale while the party is in camp, whether he walks with it or waits there, before the camp's other errands. (In camp nothing of what the party is
/// seen to on the road is come to: he waited there hungry through three visits on 2026-12-23, an artefact for him in the lead's pack.)
pub(crate) fn fed_in_camp(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if !player.state.in_camp(host) || player.state.resting || player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    let begun = |asked: Instant| player.story.dialog_seen.is_some_and(|seen| seen > asked);
    if player.story.hunger.talks.1.is_some_and(|asked| asked.elapsed() < BEGINS && !begun(asked)) {
        return Ok(Some(Step::Waited("Gale is spoken to".into())));
    }
    feed_the_hungry(player, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hunger_is_as_bad_as_its_worst_status() {
        assert_eq!(hunger_stage([false, false, false]), None);
        assert_eq!(hunger_stage([true, false, false]), Some(1));
        assert_eq!(hunger_stage([false, false, true]), Some(3));
        assert_eq!(hunger_stage([true, true, false]), Some(2));
    }

    #[test]
    fn a_hungry_gale_is_given_an_artefact_or_told_to_wait_in_camp() {
        use crate::play::dialog::{choose, Answer};
        let offered = |texts: &[&str]| texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect::<Vec<_>>();
        // (His talk on the road, as the game offered it on 2026-12-13.)
        let talk = offered(&[
            "1. I think I have a magical artefact you'll be interested in.",
            "2. I was wondering, that condition of yours, why does it require magic?",
            "3. What do you make of having a vampire in our camp?",
            "4. I need you to remain in the camp for a while, rather than on the road with me.",
        ]);
        let gift = offered(&[
            "1. Give Gale a magic artefact.",
            "2. What will happen to this item should I give it to you?",
            "3. The items you want are more use to me unconsumed. You can't have anything yet.",
            "4. [PERSUASION] I can't help just now. Bear with me, please.",
        ]);
        assert_eq!(choose(&talk, FEEDING, &[]), Some(0));
        assert_eq!(choose(&gift, FEEDING, &[]), Some(0));
        assert_eq!(choose(&talk, BENCHING, &[]), Some(3), "left in camp only where that is wished for");
        // (What he was answered after a window closed on nothing at 17:26:47 on 2026-12-23: the first of these, and the window came up again.)
        let again = offered(&[
            "1. Give Gale a suitable artefact.",
            "2. I'll give you the item you need when I'm ready, and not before.",
            "3. [PERSUASION] You must be patient, Gale. I will help, but I can't do it right now.",
            "4. I'm not giving you anything. Not now, not ever.",
        ]);
        assert_eq!(choose(&again, PUT_OFF, &[]), Some(2));
        assert_ne!(choose(&talk, &[], &[]), Some(3), "never sent away otherwise");
    }

    #[test]
    fn a_cheap_thing_is_taken_off_its_wearer_only_where_nothing_else_is_spare() {
        let meal = |at: usize, held: bool, worth: i64| Meal { at, item: format!("thing {at}"), held, worth };
        assert_eq!(choice(vec![meal(0, true, 90), meal(1, false, 310), meal(2, false, 120)]).map(|m| m.at), Some(2), "what nobody wears, the cheapest of it");
        assert_eq!(choice(vec![meal(0, true, 310), meal(1, true, 90)]).map(|m| m.at), Some(1), "the gloves, not the bow");
        assert!(choice(vec![meal(0, true, 270)]).is_none(), "a good thing stays on its wearer");
    }

    #[test]
    fn gale_is_given_only_what_is_safe_to_lose() {
        assert!(a_meal("UNI_GOB_SeluneAmulet_01234567-89ab-cdef-0123-456789abcdef"));
        assert!(a_meal("UNI_DEN_HarpyMeal_NestRing"));
        assert!(!a_meal("MAG_TheBloodOfLathander_Mace_01234567-89ab-cdef-0123-456789abcdef"), "rare gear is not his");
        assert!(!a_meal("UNI_UND_MonkAmulet_01234567-89ab-cdef-0123-456789abcdef"));
    }

    #[test]
    fn the_gift_s_window_is_read_cell_by_cell() {
        // (As the bot reads it: the grid's items, which have no name, are not in the tree, the cells in them are.)
        let node = |id: i64, kind: &str, name: &str, selected: Option<i64>, children: Vec<Node>| Node { id, kind: kind.into(), name: name.into(), selected, children, ..Node::default() };
        let cell = |id: i64| Node { rect: Some([806.0, 395.0, 51.0, 51.0]), ..node(id, "ls.LSEntityObject", "CellRoot", None, vec![node(id + 100, "ContentPresenter", "Presenter", None, vec![])]) };
        let grid = |cells: Vec<Node>| vec![node(9, "ls.LSGrid", "ContainerGrid", None, cells)];
        let window = node(
            1,
            "ls.UIWidget",
            "Donate",
            None,
            vec![node(2, "ListBox", "Inventory", None, grid(vec![cell(10), cell(11)])), node(3, "ListBox", "Inventory", Some(1), grid(vec![cell(20), cell(21)]))],
        );
        let holds = |item: &str| Held { item: item.into(), ..Held::default() };
        let held = HashMap::from([(11, holds("locket")), (20, holds("")), (21, holds("robe"))]);
        let at = Some([831.5, 420.5]);
        assert_eq!(
            cells(&window, &held),
            [Cell { at, picked: false, item: "locket".into() }, Cell { at, picked: true, item: "robe".into() }],
            "an empty cell is none, and each list counts for itself"
        );
        assert!(cells(&window, &HashMap::new()).is_empty(), "not filled yet");
    }
}
