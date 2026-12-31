//! Getting the fallen up again out of a fight: a hand to one who is down, a scroll of revivify over one who is dead.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::json;

use super::{HURT, LOG};
use crate::bridge::osi::{flat_distance, guid};
use crate::bridge::BridgeError;
use crate::play::combat::budget::{payable, Cost};
use crate::play::combat::kit;
use crate::play::story::chart::CHAMBER_LIP;
use crate::play::story::walkthrough::CHAMBER_LOOK;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The status of a character that is down (and can be helped up).
const DOWNED: &str = "DOWNED";
/// How long a helper is given to reach a downed party member and help them up before being asked again, in the game's time,
/// and the least and the most of it.
const HELP_EVERY_GAME: (f64, f64, f64) = (8.0, 1.0, 6.0);
/// How many times a fallen member is gone to before it is left to other means (a rest) for a while (a helper with no walk to them).
const HELP_TRIES: u32 = 8;
/// How long it is left then.
const HELP_LEFT: Duration = Duration::from_secs(5 * 60);
/// How near a downed party member the helper walks before helping (Help is a touch).
const HELP_REACH: f64 = 2.0;
/// How far apart the helper and the fallen are at most for a walk to bring them together, in metres (a camp lies off its level's map, hundreds of metres from any ground of it).
const FAR_APART: f64 = 300.0;

/// How much of its life a member helped up is healed to at least before the game is saved and the party goes on.
const HELPED_UP: f64 = 0.35;
/// How many potions and spells at most go on the members helped up before the party goes on as it is.
const HELPED_MENDS: u32 = 6;
/// How soon after a help up a member found down again counts as laid down again (by what lies about them).
const DOWN_AGAIN: Duration = Duration::from_secs(90);
/// How far about a member laid down again the living enemies and the ground that hurts are looked for, in metres.
const DOWN_LOOK: f64 = 40.0;
/// The healing spells cast out of a fight, the one that mends most first.
const HEALS: [&str; 2] = ["Target_CureWounds", "Target_HealingWord"];

/// Who of the party drinks, casts or is healed now, and since when: each for itself, for all of them can drink at once. (One after another the four drank a potion every second and a half for half a
/// minute, behind the haunted corridor of Lady Jannath's estate, 2026-12-30.)
#[derive(Debug, Clone, Default)]
pub(super) struct Mending(BTreeMap<String, Instant>);

impl Mending {
    /// Whether `who` is about it yet.
    fn busy(&self, who: &str) -> bool {
        self.0.get(guid(who)).is_some_and(|since| since.elapsed() < PATCH_TIME)
    }

    /// Notes that `who` begins now.
    fn begin(&mut self, who: &str) {
        self.0.insert(guid(who).to_string(), Instant::now());
    }
}

impl super::Upkeep {
    /// Whether somebody of the party drank, cast or was healed out of a fight later than `seen`: whoever stands for that stands for a reason. (The seven potions a companion drank after the drop into
    /// the Chamber of Command were counted as standing still, and the room was given up at its open door, 2026-12-31.)
    pub(in crate::play::story) fn healed_after(&self, seen: Instant) -> bool {
        self.patched.0.values().any(|since| *since > seen)
    }
}

/// Heals `member` (at `hp` of `max`) out of a fight: a potion it carries, or a healing spell of whoever of `party` knows one and has a
/// slot for it (`spells` casts at most for the objective `name`, counted with the potions when `count_potions`). The step, or None
/// where nothing is left to heal with. (Used before a hard fight no rest can be had for, and after a help up.)
pub(super) fn mend(
    player: &mut Player,
    party: &[String],
    member: &str,
    (hp, max): (i64, i64),
    (name, limit): (&'static str, u32),
    why: &str,
    count_potions: bool,
) -> Result<Option<Step>, BridgeError> {
    let spent = player.story.upkeep.patch_casts.filter(|(of, _)| *of == name).map_or(0, |(_, casts)| casts);
    let asked: Vec<(&str, &str)> = crate::play::combat::tactics::POTIONS.iter().map(|potion| (*potion, member)).collect();
    if !count_potions || spent < limit {
        let mut own = player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next();
        if own.is_none() {
            // (Out of another's pack, as a player hands one over: from the Shadowfell Lae'zel went on to Moonrise's gate at eight hit points of a hundred and thirty-five, Shadowheart
            // at thirty-three, all the potions in the Dark Urge's pack, 2026-12-24.)
            for giver in party.iter().filter(|giver| giver.as_str() != member) {
                let carried: Vec<(&str, &str)> = crate::play::combat::tactics::POTIONS.iter().map(|potion| (*potion, giver.as_str())).collect();
                if let Some(potion) = player.bridge.items_in_inventories(&carried)?.into_iter().flatten().next() {
                    log_info!(LOG, "{member} is handed a healing potion out of {giver}'s pack");
                    player.bridge.call("ToInventory", &[json!(potion), json!(member), json!(1), json!(0), json!(0)])?;
                    own = player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next();
                    // (It comes a moment later: drunk at the next look. Till 2026-12-30 a spell slot went in its place each time.)
                    if own.is_none() {
                        return Ok(Some(Step::Acted("handed a healing potion over".into())));
                    }
                    break;
                }
            }
        }
        if let Some(potion) = own {
            log_info!(LOG, "{member} drinks a healing potion {why} ({hp}/{max})");
            player.bridge.use_item(member, &potion, "bg3bot_drink")?;
            player.story.upkeep.patched.begin(member);
            if count_potions {
                player.story.upkeep.patch_casts = Some((name, spent + 1));
            }
            return Ok(Some(Step::Acted("drank a potion".into())));
        }
    }
    if spent >= limit {
        return Ok(None);
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    for (spell, healer) in HEALS.iter().flat_map(|spell| party.iter().map(move |healer| (*spell, healer))) {
        if player.story.upkeep.patched.busy(healer) || !player.bridge.has_spell(healer, spell)? {
            continue;
        }
        let cost = player.combat.costs.of(spell);
        let Some(paid) = crate::play::combat::budget::payable(player, healer, spell, &cost, 0.0)? else { continue };
        log_info!(LOG, "{healer} casts {spell} on {member} {why} ({hp}/{max})");
        player.combat.ledger.charge(healer, &paid, spell);
        player.bridge.use_spell(healer, spell, member)?;
        player.story.upkeep.patched.begin(member);
        player.story.upkeep.patched.begin(healer);
        player.story.upkeep.patch_casts = Some((name, spent + 1));
        return Ok(Some(Step::Acted(format!("cast {spell}"))));
    }
    Ok(None)
}

/// How much of its life a member goes into a hard fight with at least, where no rest gives it back.
const PATCHED: f64 = 0.7;
/// How much of its life a member jumps down into the Chamber of Command with at least: the thirteen metres cost nearly half of it.
const FALLS_WITH: f64 = 0.8;
/// How near the drop into it everybody stands for a scroll of Feather Fall to be read there, in metres: the spell reaches nine about its reader.
const FEATHERED: f64 = 8.0;
/// How long the first by that drop wait for the rest.
const LIP_WAIT: Duration = Duration::from_secs(10);
/// How long after a blow struck out of a fight the party is still under fire.
const UNDER_FIRE: Duration = Duration::from_secs(3);
/// How long a potion drunk or a healing cast is given to take before the next.
const PATCH_TIME: Duration = Duration::from_millis(1500);
/// How many healing spells at most are cast before one hard fight: its own slots are wanted too (seven went before the
/// astral plane's guards).
const PATCH_SPELLS: u32 = 3;
/// How many healing spells at most are cast for the burning inn, where nothing else gives the party its life back.
const PATCH_SPELLS_INN: u32 = 10;

/// Heals the party where no rest can be had for it: a member short of [`PATCHED`] before a hard fight, or of [`HURT`] on any way, drinks a potion it carries,
/// or is healed by whoever knows how, and nobody walks on till that is done. (The roof of Moonrise was gone up to near death, the game barring a long rest
/// during the assault; and with fourteen potions in its pack the Dark Urge went on from Moonrise's warehouse into the towers' hall at five hit points of eighty-eight,
/// and lay down there, 2026-12-23: "dark urge low on hp fix it", the user.) Not on the way while a short rest is to be had (`breather`), which mends more at no cost. The
/// step, or None when nobody needs it or nothing is left to heal with.
pub(super) fn patch_up(player: &mut Player, breather: bool) -> Result<Option<Step>, BridgeError> {
    // (And at the burning inn, where no long rest may be had: the party went in at one hit point, and burnt.)
    let inn = player.story.holding_inn.0;
    // (And before the drop into the Chamber of Command, which costs nearly half of one's health.)
    let ahead = inn || player.story.current().is_some_and(|o| o.rested || o.name == CHAMBER_LOOK);
    if !ahead && breather || player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    // (Nor under fire: whoever stands to drink stays in it. Karlach stood before a turret of the Arcane Tower and drank fifteen potions, each worth less than its next bolts, while the
    // party's walk to shoot it down waited, 2026-12-25.)
    if player.state.last_hurt().is_some_and(|at| at.elapsed() < UNDER_FIRE) || player.story.ground.pelted() {
        return Ok(None);
    }
    let (least, spells, why) = if ahead { (PATCHED, PATCH_SPELLS, "before the fight ahead") } else { (HURT, HELPED_MENDS, "before the party goes on") };
    // (A fall costs the same of whoever falls, however mild the campaign: healed up for it, where no scroll of Feather Fall is to be read at the lip.)
    let drops = player.story.current().is_some_and(|o| o.name == CHAMBER_LOOK);
    let party = crate::play::story::party(player)?;
    let falls = drops && !kit::has_feathers(player, &party)?;
    let least = if falls { FALLS_WITH } else { player.campaign.difficulty.share(least) };
    if drops && !falls {
        if let Some(step) = feathered(player, &party)? {
            return Ok(Some(step));
        }
    }
    let mut mending = false;
    for member in &party {
        let (Some(hp), Some(max)) = (player.bridge.hitpoints(member)?, player.bridge.max_hitpoints(member)?) else { continue };
        if hp <= 0 || max <= 0 || hp as f64 >= least * max as f64 {
            continue;
        }
        if player.story.upkeep.patched.busy(member) {
            mending = true;
            continue;
        }
        let name = player.story.current().map_or("", |o| o.name);
        if let Some(step) = mend(player, &party, member, (hp, max), (name, if inn { PATCH_SPELLS_INN } else { spells }), why, false)? {
            return Ok(Some(step));
        }
    }
    Ok(mending.then(|| Step::Waited("healing up before going on".into())))
}

/// Has a scroll of Feather Fall read for the `party` once all of it stands by the drop into the Chamber of Command, the first there waiting [`LIP_WAIT`] for the rest: the step. (The host went over
/// the lip before the others had come up, the scroll unread: the fall took three quarters of their health, 2026-12-29.)
fn feathered(player: &mut Player, party: &[String]) -> Result<Option<Step>, BridgeError> {
    let mut by_it = 0;
    for member in party {
        by_it += usize::from(player.bridge.position(member)?.is_some_and(|at| flat_distance(at, CHAMBER_LIP) < FEATHERED && (at[1] - CHAMBER_LIP[1]).abs() < 3.0));
    }
    if by_it == 0 {
        player.story.upkeep.by_the_lip = None;
        return Ok(None);
    }
    if by_it < party.len() && player.story.upkeep.by_the_lip.get_or_insert_with(Instant::now).elapsed() < LIP_WAIT {
        return Ok(Some(Step::Waited("the party comes up to the drop, for a scroll of Feather Fall".into())));
    }
    let Some(done) = kit::feathers(player, party)? else { return Ok(None) };
    log_info!(LOG, "{done}");
    for member in party {
        player.story.upkeep.patched.begin(member);
    }
    Ok(Some(Step::Acted(done)))
}

/// Says what lies about `down`, found down again within [`DOWN_AGAIN`] of being helped up: the living enemies near, and whether the
/// ground that hurts is under them. (Nothing told why Shadowheart fell again and again, 2026-12-21.)
fn down_again(player: &mut Player, down: &str) -> Result<(), BridgeError> {
    let mut foes = Vec::new();
    for other in player.bridge.characters_around(down, DOWN_LOOK)? {
        if !player.bridge.is("IsDead", &other)? && player.bridge.is_enemy(down, &other)? {
            foes.push(format!("{other} ({:.0} m)", player.bridge.distance(down, &other)?.unwrap_or(-1.0)));
        }
    }
    let burning = ["BURNING", "POISONED", "BLEEDING", "ACID"].into_iter().filter(|s| player.bridge.has_status(down, s).unwrap_or(false)).collect::<Vec<_>>();
    log_warning!(LOG, "{down} is down again within {} s of being helped up: enemies near {foes:?}, statuses {burning:?}", DOWN_AGAIN.as_secs());
    Ok(())
}

/// Helps a downed party member up, as a player does out of a fight (a living member walks over and uses Help); once
/// nobody is down, the game is saved if a fight's save waited for it. The step, or None when nobody is down.
pub(super) fn help_up(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let mut down = None;
    let mut able = Vec::new();
    let mut hurt: Option<(String, i64, i64)> = None;
    for member in crate::play::story::party(player)? {
        // (The dead are not helped up: they are raised, by a scroll or by Withers.)
        if player.bridge.is("IsDead", &member)? {
            continue;
        }
        match player.bridge.hitpoints(&member)? {
            // (Down, not merely at no hit points: the story's own damage can leave a character standing with
            // none, whom no helping hand does anything for: a rest does. And one down may have one, given it by a scene.)
            Some(..=1) if player.bridge.has_status(&member, DOWNED)? => down = down.or(Some(member)),
            Some(hp) if hp > 0 => {
                // (One got up has a point or a few: the next scratch lays them down again. Shadowheart was helped up four times in a minute, 2026-12-21.)
                if let Some(max) = player.bridge.max_hitpoints(&member)?.filter(|max| *max > 0 && (hp as f64) < HELPED_UP * *max as f64) {
                    if hurt.as_ref().is_none_or(|(_, h, m)| (hp as f64 / max as f64) < *h as f64 / *m as f64) {
                        hurt = Some((member.clone(), hp, max));
                    }
                }
                able.push(member);
            }
            _ => {}
        }
    }
    let Some(down) = down else {
        if let (true, Some((member, hp, max))) = (player.story.upkeep.helped, hurt) {
            if player.story.upkeep.patched.busy(&member) {
                return Ok(Some(Step::Waited(format!("{member} is healed after the help up"))));
            }
            if let Some(step) = mend(player, &able, &member, (hp, max), ("helped up", HELPED_MENDS), "after the help up", true)? {
                return Ok(Some(step));
            }
        }
        if std::mem::take(&mut player.story.upkeep.helped) {
            log_info!(LOG, "everybody is up: saving the game (quicksave)");
            player.save()?;
        }
        return Ok(None);
    };
    // (Whoever stands nearest helps: the host, a quarter of a kilometre off, was sent to help for five minutes while a
    // companion stood a few steps from the fallen.)
    let mut helper: Option<(f64, String)> = None;
    for member in able {
        let d = player.bridge.distance(&member, &down)?.unwrap_or(f64::MAX);
        if helper.as_ref().is_none_or(|(best, _)| d < *best) {
            helper = Some((d, member));
        }
    }
    let Some((_, helper)) = helper else { return Ok(None) };
    if player.story.upkeep.last_help.is_some_and(|t| t.elapsed() < crate::play::story::at_speed(player, HELP_EVERY_GAME)) {
        return Ok(Some(Step::Waited(format!("{helper} helps {down} up"))));
    }
    // (One of them in the camp and the fallen out in the world, or the other way about: no walk leads from the one to the other, and the help
    // is asked for in vain; it is left to a rest, or to the camp's being left. Forty tries were made so, 2026-12-21.)
    if player.bridge.distance(&helper, &down)?.is_none_or(|d| d > FAR_APART) {
        let fallen = &mut player.story.upkeep.fallen;
        if fallen.2.is_none_or(|since| since.elapsed() >= HELP_LEFT) {
            log_info!(LOG, "{down} lies out of the helper {helper}'s reach (not on the same ground): left to a rest for a while");
            *fallen = (down, 0, Some(Instant::now()));
        }
        return Ok(None);
    }
    let again = player.story.upkeep.helped_at.get(&down).is_some_and(|t| t.elapsed() < DOWN_AGAIN);
    if again {
        down_again(player, &down)?;
    }
    let fallen = &mut player.story.upkeep.fallen;
    if fallen.0 != down {
        *fallen = (down.clone(), 0, None);
    }
    if fallen.2.is_some_and(|since| since.elapsed() < HELP_LEFT) {
        return Ok(None);
    }
    fallen.1 += 1;
    if fallen.1 > HELP_TRIES {
        log_info!(LOG, "{down} is not got up after {HELP_TRIES} tries: left to a rest for a while");
        *fallen = (down, 0, Some(Instant::now()));
        return Ok(None);
    }
    player.story.upkeep.last_help = Some(Instant::now());
    player.story.upkeep.helped = true;
    if player.bridge.distance(&helper, &down)?.is_some_and(|d| d > HELP_REACH) {
        log_info!(LOG, "{helper} goes over to {down}, who is down");
        if crate::play::story::travel::join(player, &helper, &down)? {
            return Ok(Some(Step::Acted("went over to a downed ally".into())));
        }
        // (No way of the map's to be had, the ground about them kept off since they were harmed on it: the game walks the
        // helper up itself. Nothing was ordered, eight times over, and the party stood fifty seconds by its fallen.)
        log_info!(LOG, "no walk of the map's to {down}: the help is asked for from where {helper} stands");
    }
    log_info!(LOG, "{helper} helps {down} up");
    player.story.upkeep.helped_at.insert(down.clone(), Instant::now());
    player.bridge.call("UseSpell", &[json!(helper), json!("Target_Help"), json!(down), json!(down), json!(0)])?;
    Ok(Some(Step::Acted("helped a downed ally up".into())))
}

/// How long one of the party is at no hit points, neither dead nor down, before a rest is what it is taken to need: until then it
/// may be dying yet (falling, burning), and the game says so a moment later.
const AT_NONE: Duration = Duration::from_secs(5);

/// Who of the party was seen at no hit points, and since when.
#[derive(Debug, Clone, Default)]
pub(super) struct AtNone(Vec<(String, Instant)>);

impl AtNone {
    /// Whether `member`, at no hit points now, has been so for [`AT_NONE`]: noted from the first time it is asked.
    pub(super) fn stands(&mut self, member: &str) -> bool {
        match self.0.iter().find(|(who, _)| who == member) {
            Some((_, since)) => since.elapsed() > AT_NONE,
            None => {
                self.0.push((member.to_string(), Instant::now()));
                false
            }
        }
    }

    /// Notes that `member` has hit points again.
    pub(super) fn up(&mut self, member: &str) {
        self.0.retain(|(who, _)| who != member);
    }
}

/// A scroll of revivify (its template): what a party carries against a member's death.
pub(crate) const REVIVIFY_SCROLL: &str = "LOOT_SCROLL_Revivify_c1c3e4fb-d68c-4e10-afdc-d4550238d50e";
/// The spell the scroll holds.
const REVIVIFY: &str = "Teleportation_Revivify_Scroll";
/// The spell of whoever raises the dead by its own class (a cleric from the fifth level on), for a slot of the third level. (Shadowheart knew it in five runs, and only bought scrolls were read,
/// till 2026-12-28.)
pub(crate) const RAISES_DEAD: &str = "Teleportation_Revivify";
/// How near the dead the reader of the scroll walks, and from how far it reads at most where no walk leads nearer.
const REVIVE_REACH: (f64, f64) = (3.0, 8.0);
/// How long a reading of the scroll is given to raise the dead before it is read again.
const REVIVE_TIME: Duration = Duration::from_secs(8);
/// How many readings that raise nobody the bot makes before it leaves the dead to other means.
const REVIVE_TRIES: u32 = 3;

/// A scroll being read over a dead party member.
#[derive(Debug, Clone)]
pub(super) struct Reviving {
    /// who reads it
    reader: String,
    /// over whom
    dead: String,
    /// since when
    since: Instant,
    /// what it cost, where it is a spell of the reader's own and no scroll
    paid: Option<Cost>,
    /// the newest event as it was cast
    seq: i64,
}

/// The one of `living` who can raise the dead by a spell of its own now, and what that costs.
fn raiser(player: &Player, living: &[String]) -> Result<Option<(String, Cost)>, BridgeError> {
    let cost = player.combat.costs.of(RAISES_DEAD);
    for member in living {
        if !player.bridge.has_spell(member, RAISES_DEAD)? || player.bridge.silenced(member)? {
            continue;
        }
        if let Some(paid) = payable(player, member, RAISES_DEAD, &cost, 0.0)? {
            return Ok(Some((member.clone(), paid)));
        }
    }
    Ok(None)
}

/// The party's dead (the host among them) and its living, each by name.
fn dead_and_living(player: &Player, host: &str) -> Result<(Vec<String>, Vec<String>), BridgeError> {
    let (mut dead, mut living) = (Vec::new(), Vec::new());
    for member in std::iter::once(host.to_string()).chain(player.story.companions()) {
        if !crate::bridge::osi::same(&member, host) && !player.bridge.in_party(&member)? {
            continue;
        }
        if player.bridge.is("IsDead", &member)? {
            dead.push(member);
        } else if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            living.push(member);
        }
    }
    Ok((dead, living))
}

/// How long after a fight those who fell beside the party in it are raised, and how far off they lie at most, in metres.
const MOURNED: (Duration, f64) = (Duration::from_secs(60), 40.0);

/// The nearest of the dead who fought beside the party in the fight just won, for a scroll the party can spare: the Gondians, the Harpers, the Fists are to live through every battle (the user,
/// 2026-12-17), and in the midst of one a scroll is read over none that an enemy stands by. Each is read over once.
fn mourned(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    let Some((over, around)) = player.combat.mourned.clone() else { return Ok(None) };
    let near = |player: &Player, one: &String| player.bridge.distance(host, one).map(|d| d.is_some_and(|d| d <= MOURNED.1));
    if over.elapsed() < MOURNED.0 && !player.state.in_camp(host) && crate::play::combat::spare_scrolls(player)? {
        for one in crate::play::combat::fallen_of(player, host, &around)? {
            if near(player, &one)? {
                return Ok(Some(one));
            }
        }
    }
    player.combat.mourned = None;
    Ok(None)
}

/// How many scrolls of revivify the packs of `members` hold, the fallen's too (one of the living takes them from the body).
fn revivify_scrolls(player: &Player, members: &[String]) -> Result<i64, BridgeError> {
    let asks: Vec<serde_json::Value> = members.iter().map(|m| json!({ "query": "TemplateIsInInventory", "args": [REVIVIFY_SCROLL, m, null] })).collect();
    Ok(player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(serde_json::Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// What Withers asks to raise one of the dead, in gold.
const WITHERS_ASKS: i64 = 200;

/// How long nobody gets nearer the dead before they are taken for out of reach, and how much nearer counts, in metres.
const BODY_FAR: (Duration, f64) = (Duration::from_secs(25), 2.0);

/// How long Withers is given to raise whom he was asked to before a scroll is read over them in camp.
const WITHERS_TAKES: Duration = Duration::from_secs(30);
/// How far from the living in camp a body lies that was left out in the land, in metres (the camp is a place of its own, far from all).
const LEFT_BEHIND: f64 = 150.0;

/// Notes how far from the body `dead` the living have got, `far` metres now.
fn note_body(body: &mut Option<(String, f64, Instant)>, dead: &str, far: f64) {
    if body.as_ref().is_none_or(|(of, nearest, _)| of != dead || far < nearest - BODY_FAR.1) {
        *body = Some((dead.to_string(), far, Instant::now()));
    }
}

/// Whether the dead of a party cannot be raised: `dead` of them, the host among them or not (`host`), with so many `scrolls` of
/// revivify in all the packs and so much `gold`. The scrolls raise the host first, and whoever is left Withers raises, whom the
/// host asks.
fn beyond_raising(dead: i64, host: bool, living: usize, scrolls: i64, gold: i64) -> bool {
    dead > 0 && (living == 0 || (host && scrolls == 0) || gold < WITHERS_ASKS * (dead - scrolls).max(0))
}

/// Whether party members lie dead (the host among them) who cannot be raised, so that a save is to be loaded. (Two dead and more
/// were once taken for a fight all but lost, whatever could raise them: Lae'zel had struck the Farslayer of Bhaal down alone,
/// the other three lying with their scrolls about her and nine thousand gold in the purse, when the bot loaded the save before
/// the fight, 2026-12-16.)
pub(crate) fn unraisable(player: &Player, host: &str) -> Result<bool, BridgeError> {
    let (dead, living) = dead_and_living(player, host)?;
    if dead.is_empty() {
        return Ok(false);
    }
    let host_dead = dead.iter().any(|d| crate::bridge::osi::same(d, host));
    if host_dead && player.travel.solo {
        // (Fallen where only one may walk: nobody comes to raise it.)
        return Ok(true);
    }
    // (Where no walk leads: the hero drowned in the Iron Throne, washed up a kilometre from the others, and they stood with their
    // scrolls for minutes, 2026-12-16.)
    // (Unless Withers raises them, who asks no body of anybody: Lae'zel lay at the foot of a chasm, the party in camp beside him with
    // near a thousand gold, and the save was loaded instead, 2026-12-18.)
    if let Some((body, far, since)) = &player.story.upkeep.body {
        if since.elapsed() > BODY_FAR.0 && dead.contains(body) {
            let gold = crate::play::story::loot::gold(player, living.first().map_or(host, String::as_str))?;
            if host_dead || gold < WITHERS_ASKS * dead.len() as i64 {
                log_info!(LOG, "{body} lies dead {far:.0} m off and nobody gets nearer, and {gold} gold is not what Withers asks: not to be raised");
                return Ok(true);
            }
            return Ok(false);
        }
    }
    let packs: Vec<String> = dead.iter().chain(&living).cloned().collect();
    // (A cleric's own spell raises one as a scroll does.)
    let scrolls = revivify_scrolls(player, &packs)? + i64::from(raiser(player, &living)?.is_some());
    let gold = crate::play::story::loot::gold(player, living.first().map_or(host, String::as_str))?;
    let lost = beyond_raising(dead.len() as i64, host_dead, living.len(), scrolls, gold);
    if lost {
        log_info!(LOG, "{} of the party dead, {} living, {scrolls} scrolls of revivify among them, {gold} gold: not to be raised", dead.len(), living.len());
    }
    Ok(lost)
}

/// Raises a dead party member with a scroll of revivify, as a player does: a living member who carries one walks up
/// to the dead and reads it (the scroll is spent once the dead stands again: the story's call that casts its spell
/// does not take it). The step, or None when nobody is dead, no scroll is left, or the readings raised nobody.
pub(super) fn revive(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if let Some(r) = player.story.upkeep.reviving.clone() {
        if !player.bridge.is("IsDead", &r.dead)? {
            if r.paid.is_some() {
                log_info!(LOG, "{} stands again by {}'s spell", r.dead, r.reader);
            } else {
                log_info!(LOG, "{} stands again: {}'s scroll of revivify is spent", r.dead, r.reader);
                player.bridge.call("TemplateRemoveFrom", &[json!(REVIVIFY_SCROLL), json!(r.reader), json!(1)])?;
            }
            player.story.upkeep.reviving = None;
            player.story.upkeep.revive_tries = 0;
            return Ok(Some(Step::Acted("raised a fallen party member".into())));
        }
        if r.since.elapsed() < REVIVE_TIME {
            return Ok(Some(Step::Waited("a scroll of revivify is being read".into())));
        }
        // (Cast and to no end, it is spent all the same.)
        if let Some(paid) = r.paid.as_ref().filter(|paid| !player.state.has_cast(&r.reader, r.seq, &player.combat.costs.ordered(RAISES_DEAD, paid.slot))) {
            player.combat.ledger.refund(&r.reader, paid, RAISES_DEAD);
        }
        player.story.upkeep.reviving = None;
    }
    if player.story.upkeep.revive_tries >= REVIVE_TRIES {
        return Ok(None);
    }
    // (Nor while Withers, paid a moment ago, is raising them: a scroll was read over Lae'zel as she stood up, and was spent for nothing.)
    if player.story.upkeep.last_raise.is_some_and(|asked| asked.elapsed() < WITHERS_TAKES) && player.state.in_camp(host) {
        return Ok(None);
    }
    let (mut dead, living) = dead_and_living(player, host)?;
    if dead.is_empty() {
        player.story.upkeep.revive_tries = 0;
        dead.extend(mourned(player, host)?);
    }
    let Some(fallen) = dead.first() else {
        player.story.upkeep.body = None;
        return Ok(None);
    };
    // (A body no walk leads to, or one left out in the land while the party is in camp, is no scroll's: Withers raises it.)
    let out_of_reach = player.story.upkeep.body.as_ref().is_some_and(|(of, _, since)| of == fallen && since.elapsed() > BODY_FAR.0);
    let left_behind = player.state.in_camp(host) && living.first().is_some_and(|l| player.bridge.distance(l, fallen).ok().flatten().is_none_or(|d| d > LEFT_BEHIND));
    if out_of_reach || left_behind {
        player.combat.mourned = None;
        return Ok(None);
    }
    let mut reader = None;
    for member in &living {
        // (Not one who is silenced: a scroll's words cannot be spoken in the Silent Library, and the reading goes on for ever there.)
        if player.bridge.item_in_inventory(REVIVIFY_SCROLL, member)?.is_some() && !player.bridge.silenced(member)? {
            reader = Some(member.clone());
            break;
        }
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let by_spell = if reader.is_none() { raiser(player, &living)? } else { None };
    let (reader, paid) = by_spell.map_or((reader, None), |(who, paid)| (Some(who), Some(paid)));
    let Some(reader) = reader else {
        // (The scrolls may all lie with the fallen: one of the living walks up to the body and takes one, as a player
        // loots it.)
        for body in &dead {
            let Some(scroll) = player.bridge.item_in_inventory(REVIVIFY_SCROLL, body)? else { continue };
            let Some(taker) = living.first() else { break };
            if !crate::play::story::travel::walk_up(player, taker, body, 1.5, crate::play::story::TAKE_RANGE, "a scroll from the fallen")? {
                let far = player.bridge.distance(taker, body)?.unwrap_or(f64::MAX);
                note_body(&mut player.story.upkeep.body, body, far);
                return Ok(Some(Step::Acted(format!("{taker} walks up to {body}, who carries the scrolls"))));
            }
            log_info!(LOG, "{taker} takes a scroll of revivify from {body}");
            player.bridge.call("ToInventory", &[json!(scroll), json!(taker), json!(1), json!(0), json!(0)])?;
            return Ok(Some(Step::Acted("took a scroll of revivify".into())));
        }
        player.combat.mourned = None;
        return Ok(None);
    };
    if !crate::play::story::travel::walk_up(player, &reader, fallen, REVIVE_REACH.0, REVIVE_REACH.1, "raising the fallen")? {
        let far = player.bridge.distance(&reader, fallen)?.unwrap_or(f64::MAX);
        note_body(&mut player.story.upkeep.body, fallen, far);
        return Ok(Some(Step::Acted(format!("{reader} walks up to {fallen}, who is dead"))));
    }
    player.story.upkeep.revive_tries += 1;
    if let Some((_, around)) = &mut player.combat.mourned {
        around.retain(|one| !crate::bridge::osi::same(one, fallen));
    }
    if let Some(paid) = &paid {
        log_info!(LOG, "{reader} raises {fallen} with a spell of its own");
        let order = player.combat.costs.ordered(RAISES_DEAD, paid.slot);
        player.bridge.use_spell(&reader, &order, fallen)?;
        player.combat.ledger.charge(&reader, paid, RAISES_DEAD);
    } else {
        log_info!(LOG, "{reader} reads a scroll of revivify over {fallen}");
        player.bridge.use_spell(&reader, REVIVIFY, fallen)?;
    }
    player.story.upkeep.reviving = Some(Reviving { reader, dead: fallen.clone(), since: Instant::now(), paid, seq: player.state.cursor });
    Ok(Some(Step::Acted("read a scroll of revivify".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_the_party_drink_at_once() {
        let mut mending = Mending::default();
        mending.begin("S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604");
        assert!(mending.busy("ad9af97d-75da-406a-ae13-7071c563f604"), "by either of its names");
        assert!(!mending.busy("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12"), "each for itself");
    }

    #[test]
    fn a_body_nobody_gets_nearer_to_is_out_of_reach() {
        let mut body = None;
        note_body(&mut body, "Tav", 1036.0);
        let first = body.clone().unwrap();
        note_body(&mut body, "Tav", 1035.5);
        assert_eq!(body.clone().unwrap(), first, "no nearer");
        note_body(&mut body, "Tav", 900.0);
        assert_eq!(body.clone().unwrap().1, 900.0, "on the way to it");
        note_body(&mut body, "Wyll", 950.0);
        assert_eq!(body.unwrap().0, "Wyll");
    }

    #[test]
    fn the_dead_are_raised_by_scrolls_and_by_gold() {
        assert!(!beyond_raising(0, false, 4, 0, 0), "nobody is dead");
        assert!(!beyond_raising(3, true, 1, 3, 0), "a scroll for each of the three");
        assert!(!beyond_raising(3, true, 1, 1, 400), "a scroll for the host, gold for the others");
        assert!(beyond_raising(3, true, 1, 1, 300), "too little gold for two");
        assert!(beyond_raising(1, true, 3, 0, 9000), "the host asks Withers: nobody asks for the host");
        assert!(beyond_raising(4, true, 0, 4, 9000), "nobody is left to read a scroll");
    }
}
