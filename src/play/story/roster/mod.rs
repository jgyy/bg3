//! Who walks with the host. A companion's own quest is played with them along: Cazador is faced with Astarion, the Mother Superior of
//! the Sharrans with Shadowheart, and one left in camp is told of it afterwards, or leaves for it. An objective names who it needs
//! ([`Objective::with`]); where one of them is not of the party the host goes to camp, asks one of the four to stay there (the
//! game takes a companion's word for it, in a talk) and the one needed to come along. The next time the party is in its camp with nobody
//! asked for, those who walk with the host otherwise are had back. Those who stay in camp are trained there ([`drill`]).

mod drill;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::walkthrough::progress::done;
use super::walkthrough::{GALE, KARLACH, LAEZEL, MAIN_LINE, RECRUIT, SHADOWHEART, THE_BOAT};
use super::{travel, upkeep, waypoint, Objective, Player, Step};
use crate::bridge::osi::same;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::dialog::STAYS;
use crate::play::party::{walking_with, FULL_PARTY};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.roster");

/// Who of the usual three is asked to stay first where one must make room (the healer last).
const LEAVES: [&str; 3] = [GALE, LAEZEL, SHADOWHEART];
/// How long one asked to stay or to come is given to do it.
const ANSWERS: Duration = Duration::from_secs(12);
/// How often one is asked before they are left as they are. (Only the first few answers of a long list are in sight, and the one looked
/// for stands at its end: each time one is asked something else of it is got over with.)
const ASKS: u32 = 8;
/// How often Halsin is asked: his talk in Act 2 offers no way to join, only his grove and Thaniel (asked eight times and again, the host stood still in camp for ten
/// seconds at a time, 2026-12-20: "now not moving in camp").
const HALSIN_ASKS: u32 = 2;

/// How often `who` is asked before they are left as they are.
fn asks_for(who: &str) -> u32 {
    if same(who, super::walkthrough::HALSIN) {
        HALSIN_ASKS
    } else {
        ASKS
    }
}
/// How long after a journey to camp was asked for another is.
const VISIT_EVERY: Duration = Duration::from_secs(15);
/// How long after the party came to camp those in it are looked for (they are set down a moment after it).
const SETTLES: Duration = Duration::from_secs(6);
/// How long one of the party may come to camp after the host before it is taken to have been left behind.
const STRAGGLES: Duration = Duration::from_secs(3);
/// How long the host may get no nearer to one it walks up to in camp before that is given up.
const NO_WAY: Duration = Duration::from_secs(8);
/// How far from the host somebody still counts as being in the camp, in metres.
const CAMP_WIDE: f64 = 60.0;
/// How many of the objectives ahead that ask for anybody are looked at before one who came along for one is left in camp again.
const SOON: usize = 6;
/// How near one is talked to.
const TALK_AT_MOST: f64 = 4.5;
/// The lands in which the usual three are had back (the third act's: in the first act one of them was left behind on purpose).
const HAD_BACK_IN: [&str; 3] = ["BGO_Main_A", "CTY_Main_A", "IRN_Main_A"];

/// For how long a journey to camp is held to be made for those it was made for.
const SENT_FOR: Duration = Duration::from_secs(180);

/// How long after a journey to camp for company that brought nobody the next is made, at the least (doubled for each in a row, up to
/// [`FILL_MOST`] times over).
const FILL_BACKOFF: Duration = Duration::from_secs(4 * 60);
/// How many times over [`FILL_BACKOFF`] the wait for the next journey grows.
const FILL_MOST: u32 = 8;

/// One change to who walks with the host.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    /// this one stays in camp
    Out(String),
    /// this one comes along
    In(String),
}

/// What the changes remember.
#[derive(Debug, Clone, Default)]
pub(super) struct Roster {
    /// the change asked for, and when
    asked: Option<(Change, Instant)>,
    /// how often each was asked for anything, since the party came to camp for it
    asks: HashMap<String, u32>,
    /// when a journey to camp was last asked for
    visit: Option<Instant>,
    /// the step that visit is made for, while the party is on its way to the camp or in it
    pub(super) visit_for: Option<&'static str>,
    /// who was to be had back by the journey to camp made for a step that asks for nobody, and when it was made
    sent_for: Option<(Instant, Vec<&'static str>)>,
    /// since when the party has been in camp
    arrived: Option<Instant>,
    /// whether one of the usual three is not to be found in the camp the party is in, and whoever waits there takes their place
    makes_do: bool,
    /// who the host gets no nearer to, and since when
    far: Option<(String, Instant)>,
    /// the training of those who stay in camp
    drill: drill::Drill,
    /// when the party last went to camp to fetch the one the Dark Urge courts
    fetched: Option<Instant>,
    /// the last journey to camp made to fill a party short of four: when, how many in a row brought nobody, and how big the party was
    filled: Option<(Instant, u32, usize)>,
    /// when each was first seen to have agreed to the Emperor's gift without having it yet
    pub(super) agreed: HashMap<String, Instant>,
    /// how often each took the gift out of the pack, not having been called, and when last
    pub(super) consumed: HashMap<String, (u8, Instant)>,
}

/// The change that brings `party` (the host among them) nearer to having all of `wanted` in it; None where all are, or where
/// nobody can make room. `kept` makes none for anybody: the one the Dark Urge courts. (Asked to stay in camp for Jaheira's sake, Karlach heard eight other
/// questions of her partner's and stayed where she was, two minutes for nothing, 2026-12-24.) Those of `soon`, whom one of the next steps needs, make room last. (Astarion made it for
/// Gale in Ramazith's Tower, and was fetched again for Tolna's lock ninety seconds later, a second journey to camp of its own, 2026-12-28.)
fn change(party: &[String], host: &str, wanted: &[&str], kept: Option<&str>, soon: &[&str]) -> Option<Change> {
    let missing = wanted.iter().find(|w| !same(w, host) && !party.iter().any(|m| same(m, w)))?;
    if party.len() < FULL_PARTY {
        return Some(Change::In(missing.to_string()));
    }
    let spare = |m: &&String| !same(m, host) && !kept.is_some_and(|k| same(m, k)) && !wanted.iter().any(|w| same(w, m));
    // (A stand-in whose quest is done goes before any of the usual three.)
    let stand_ins = party.iter().filter(spare).filter(|m| !LEAVES.iter().any(|l| same(l, m)));
    let usual = LEAVES.iter().filter_map(|l| party.iter().filter(spare).find(|m| same(m, l)));
    stand_ins.chain(usual).min_by_key(|m| soon.iter().any(|s| same(s, m))).map(|m| Change::Out(m.clone()))
}

/// Who goes along to the last battle: the `usual` three, Karlach in Gale's place. (The brain's mind is to be broken in five rounds, and in the battle won on
/// 2026-12-22 it was Lae'zel's blows that did nearly all of it: Karlach strikes as hard, a second pair of hands for it.)
fn for_the_brain(usual: &[&'static str], host: &str) -> Vec<&'static str> {
    let hers = !same(host, KARLACH) && !usual.iter().any(|c| same(c, KARLACH));
    usual.iter().map(|c| if hers && same(c, GALE) { KARLACH } else { c }).collect()
}

/// Whether the party, short of somebody now, is filled up by the changes here: in camp, for an objective played with somebody or in the
/// lands where the usual three are had back.
pub(super) fn sees_to_it(player: &Player, host: &str) -> bool {
    if player.story.roster_of.makes_do {
        return false;
    }
    let asked = player.story.roster_of.asked.is_some();
    asked || player.state.in_camp(host) && player.story.current().is_some_and(|o| !o.with.is_empty() || HAD_BACK_IN.contains(&o.level))
}

/// Sees to it that those `o` is played with are of the party (or, in camp with nobody asked for, the usual three): the step, or None
/// when nothing is to be changed now.
pub(super) fn step(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || player.state.resting || upkeep::night_under_way(player) {
        return Ok(None);
    }
    let camped = player.state.in_camp(host);
    if !camped {
        player.story.roster_of.arrived = None;
        player.story.roster_of.makes_do = false;
    }
    // (On the way out, nobody is asked anything: told to stay in camp a moment after the button that leaves it, Karlach heard it in the streets, stood there alone for an hour and a half, and
    // the camp was gone to for her in vain, 2026-12-30.)
    if camped && player.story.upkeep.on_its_way_out() {
        return Ok(Some(Step::Waited("leaving camp".into())));
    }
    // (What somebody came along for is over, or nobody but the host is asked for, and the party in the camp still: those who walk with the host otherwise come back in before it leaves. With his
    // father heard out Wyll stayed in Lae'zel's place for all the Foundry's fights, 2026-12-31.)
    let ahead = super::walkthrough::ahead_of_us(player)?;
    let waits_there = ahead && o.with.iter().all(|with| same(with, host) || same(with, GALE));
    let over = !o.with.is_empty() && (waits_there || camped && (o.with.iter().all(|with| same(with, host)) || done(player, host, o.level, o)?));
    let for_nobody = Objective { with: &[], ..*o };
    let o = if over { &for_nobody } else { o };
    let mut usual = walking_with(host, player.story.lead);
    if ahead {
        // (Another is asked along in his place, by the upkeep.)
        usual.retain(|c| !same(c, GALE));
        player.story.roster_of.makes_do |= camped;
    }
    let brain = for_the_brain(&usual, host);
    if let Some(step) = answered(player, o)? {
        return Ok(Some(step));
    }
    // (Withers' bard: hired where the party is in camp anyway, left in peace while it plays in the streets, and let go once it has played.)
    if camped {
        if let Some(step) = upkeep::hire::step(player, host)? {
            return Ok(Some(step));
        }
    } else if upkeep::busk::sent_off(player, o)? {
        let step = to_camp(player, screen, o, &Change::Out(upkeep::busk::BARD.to_string()))?;
        if matches!(step, Some(Step::Acted(_))) {
            upkeep::busk::travelled(player);
        }
        if step.is_some() {
            return Ok(step);
        }
    }
    if !camped && upkeep::busk::sent_for(player, o)? {
        let step = to_camp(player, screen, o, &Change::In(upkeep::busk::BARD.to_string()))?;
        if matches!(step, Some(Step::Acted(_))) {
            upkeep::busk::fetching(player);
        }
        if step.is_some() {
            return Ok(step);
        }
    }
    if upkeep::busk::on(player, o)? {
        return Ok(None);
    }
    let trained = if o.with.is_empty() {
        match drill::now(player, host, o, camped)? {
            drill::Now::Step(step) => return Ok(Some(step)),
            drill::Now::With(with) => with,
            drill::Now::Nothing => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let trained: Vec<&str> = trained.iter().map(String::as_str).collect();
    let courted = player.story.lead.urge && super::company::of_the_team(player, KARLACH)?;
    let back = if o.with.is_empty() && trained.is_empty() && !camped { left_in_camp(player, host, o, &usual)? } else { Vec::new() };
    let resting = o.with.is_empty() && camped && HAD_BACK_IN.contains(&o.level);
    let next_up = if resting { called(player, host, o)? } else { Vec::new() };
    let usual = with_the_called(&usual, &next_up);
    // (Those the journey was made for, whatever step is thought of in camp: gone there for Lae'zel's sake, on the way to the Foundry's door, the party reckoned anew for the gate before it,
    // changed nobody and left again, 2026-12-30.)
    let sent_for = player.story.roster_of.sent_for.as_ref().filter(|(at, _)| camped && at.elapsed() < SENT_FOR).map(|(_, who)| who.clone()).unwrap_or_default();
    let wanted: &[&str] = match o.with {
        [] if !trained.is_empty() => &trained,
        [] if !sent_for.is_empty() => &sent_for,
        // (In the camp the party rests in before the boat, never a journey of its own.)
        [] if camped && o.name == THE_BOAT && super::company::of_the_team(player, KARLACH)? => &brain,
        [] if camped && HAD_BACK_IN.contains(&o.level) => &usual,
        [] if !back.is_empty() => &back,
        // (The one the Dark Urge courts walks with it from the day she joins, see `party::walking_with`: she is fetched from camp, not met there by chance.)
        [] if courted && (camped || fetches_her(player, host, o)?) => &[KARLACH],
        [] => return fill(player, screen, host, o),
        with => with,
    };
    // (Asked of the game itself: one who joined a moment ago is on no list of the bot's yet.)
    let mut party = super::party(player)?;
    for who in wanted {
        if !party.iter().any(|m| same(m, who)) && player.bridge.in_party(who)? {
            party.push(who.to_string());
        }
    }
    let kept = courted.then_some(KARLACH);
    let soon = if matches!(change(&party, host, wanted, kept, &[]), Some(Change::Out(_))) { needed_soon(player, host, o)? } else { Vec::new() };
    let Some(next) = change(&party, host, wanted, kept, &soon) else {
        // (What somebody was fetched for goes before all else, a journey away or not: with Jaheira along for the Guild's stand the party left the camp, put the stand off as a journey away, and
        // went straight back to have her changed for Gale, and him for her again, five changes in 80 seconds, 2026-12-30.)
        if camped && !o.with.is_empty() && !player.story.roster_of.asks.is_empty() {
            log_info!(LOG, "{}: the company for it is along: gone about at once", o.name);
            player.story.waypoints.owed.press(o.name);
        }
        player.story.roster_of.asks.clear();
        if camped {
            player.story.roster_of.sent_for = None;
        }
        return Ok(None);
    };
    if !camped {
        // (Nobody is fetched for what is put off as soon as they are along.)
        if !o.with.is_empty() && player.story.roster_of.visit.is_none_or(|t| t.elapsed() >= VISIT_EVERY) {
            if let Some(step) = waypoint::before_the_company(player, host, o)? {
                return Ok(Some(step));
            }
        }
        if let Some(who) = astray(player, o)? {
            log_warning!(LOG, "{}: {who} is not at home: it cannot be played without them, given up with no visit to camp", o.name);
            player.story.give_up(o.name);
            return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
        }
        let step = to_camp(player, screen, o, &next)?;
        if o.with.is_empty() && matches!(step, Some(Step::Acted(_))) {
            player.story.roster_of.fetched = Some(Instant::now());
            player.story.roster_of.sent_for = (!back.is_empty()).then(|| (Instant::now(), back.clone()));
        }
        // (Where no camp is to be had, all of Wyrm's Rock while Gortash lives, the party walks out to where one was last: it stood in the fortress for the Wyrmway, Gale at home, 2026-12-31.)
        if step.is_none() && !o.with.is_empty() && screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(false)) {
            return waypoint::out_to_rest(player, host);
        }
        return Ok(step);
    }
    if o.with.is_empty() && player.story.roster_of.makes_do {
        return Ok(None);
    }
    // (Nobody makes room for one who is not in camp.)
    if matches!(next, Change::Out(_)) && o.with.is_empty() && trained.is_empty() {
        for who in wanted {
            if !same(who, host) && !party.iter().any(|m| same(m, who)) && !player.bridge.distance(host, who)?.is_some_and(|d| d <= CAMP_WIDE) {
                if player.story.roster_of.sent_for.take().is_some() {
                    log_info!(LOG, "{who} is not to be found in the camp: nobody makes room");
                }
                return Ok(None);
            }
        }
    }
    // (Who is needed by one of the next steps makes no room; a party short of four asks for its fourth all the same. Astarion was left in camp for Gale between two locks of his, and fetched
    // again for the second, a journey to camp and back each time, 2026-12-17.)
    if matches!(&next, Change::Out(who) if soon.iter().any(|s| same(s, who))) && o.with.is_empty() && trained.is_empty() && !courted && sent_for.is_empty() {
        return Ok(None);
    }
    let arrived = *player.story.roster_of.arrived.get_or_insert_with(Instant::now);
    let (Change::Out(who) | Change::In(who)) = next.clone();
    let here = player.bridge.distance(host, &who)?.is_some_and(|d| d <= CAMP_WIDE) && !player.bridge.is("IsDead", &who)?;
    let asked = player.story.roster_of.asks.get(&who).copied().unwrap_or_default();
    if here && super::walkthrough::call_awaited(player, &who)? {
        return Ok(Some(Step::Waited(format!("the Emperor is about to speak to {who}"))));
    }
    // (One of the usual three who is not in camp, a place in the party free for another who is: whoever waits there is asked along by the upkeep. Gale had gone ahead to Mystra's shrine, and the
    // party that came to camp for its fourth left again after two seconds with nobody asked, three strong into Cazador's palace, 2026-12-28.)
    if !here && o.with.is_empty() && trained.is_empty() && party.len() < FULL_PARTY && !player.story.roster_of.makes_do {
        for c in crate::play::party::camp_candidates(host, player.story.lead) {
            if !same(c, &who) && !player.bridge.in_party(c)? && player.bridge.distance(host, c)?.is_some_and(|d| d <= CAMP_WIDE) && !player.bridge.is("IsDead", c)? {
                log_info!(LOG, "{who} is not in camp: {c} is asked along in their place");
                player.story.roster_of.makes_do = true;
                return Ok(None);
            }
        }
    }
    // (One of the party who did not come along to camp is fetched, by the upkeep: no step is given up for them.)
    if !here && arrived.elapsed() >= STRAGGLES && player.bridge.in_party(&who)? && !player.bridge.is("IsDead", &who)? {
        return Ok(None);
    }
    if !here && arrived.elapsed() < SETTLES {
        return Ok(Some(Step::Waited(format!("{who} is looked for in camp"))));
    }
    if !here || asked >= asks_for(&who) {
        // (Nobody is waited for for good: an objective that needs them is left, the usual three are made do without.)
        if !trained.is_empty() {
            log_warning!(LOG, "{who} {}: the training goes on without them", if here { "does not do as asked" } else { "is not in camp" });
            let level = player.bridge.level(host)?.unwrap_or_default();
            player.story.roster_of.asks.clear();
            if here {
                player.story.roster_of.drill.declined(&who, level);
            }
            player.story.roster_of.drill.refused(&who, level);
            return Ok(Some(Step::Acted(format!("{who} is left as they are"))));
        }
        if o.with.is_empty() {
            return Ok(None);
        }
        log_warning!(LOG, "{}: {who} {}: it cannot be played without them, given up", o.name, if here { "does not do as asked" } else { "is not in camp" });
        player.story.roster_of.asks.clear();
        player.story.give_up(o.name);
        return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
    }
    if !travel::walk_up(player, host, &who, super::TALK_NEAR, TALK_AT_MOST, "seeing to who comes along")? {
        // (No way there is no reason to stand about: it counts as asked in vain, and the training and the party go on.)
        let stalled = travel::walk_up_stalled(player, host, &who);
        let far = player.story.roster_of.far.take().filter(|(w, _)| stalled && *w == who);
        let since = far.map_or_else(Instant::now, |(_, at)| at);
        if since.elapsed() >= NO_WAY {
            log_warning!(LOG, "{}: no way leads to {who} in camp: they are left as they are", o.name);
            player.story.roster_of.asks.insert(who.clone(), ASKS);
        } else if stalled {
            player.story.roster_of.far = Some((who.clone(), since));
        }
        return Ok(Some(Step::Acted(format!("walking up to {who} in camp"))));
    }
    let wishes = if matches!(next, Change::Out(_)) { STAYS } else { RECRUIT };
    // (What they carry of the story's stays with the party.)
    if wishes == STAYS {
        crate::play::pack::take_back(player, &who, host)?;
    }
    log_info!(LOG, "{}: {who} is asked to {}", o.name, if wishes == STAYS { "stay in camp" } else { "come along" });
    player.story.roster_of.asks.insert(who.clone(), asked + 1);
    player.story.roster_of.asked = Some((next, Instant::now()));
    player.story.errand = Some(wishes);
    player.bridge.talk(&who, host)?;
    Ok(Some(Step::Acted(format!("asked {who} whether they walk with the party"))))
}

/// How long a journey to camp for company is not made again, after `fruitless` in a row brought nobody.
fn fill_wait(fruitless: u32) -> Duration {
    FILL_BACKOFF * 2u32.pow(fruitless.min(FILL_MOST.ilog2()))
}

/// How long after a journey to camp for the one the Dark Urge courts the next is made, where she did not come along.
const FETCH_EVERY: Duration = Duration::from_secs(10 * 60);

/// How long after a journey to camp to fill a party short of four the party takes no rest there.
const FILL_VISIT: Duration = Duration::from_secs(3 * 60);

impl Roster {
    /// Whether the party is in camp now for a companion to ask along, which is no night's rest (the user's wish, 2026-12-18: "i want 4 party
    /// members, can get them without long rest"): the camp is left again as soon as the companion is along.
    pub(crate) fn filling(&self) -> bool {
        self.filled.is_some_and(|(at, _, _)| at.elapsed() < FILL_VISIT)
    }
}

/// Fills a party short of four: the host goes to camp, without a night's rest, where the companions waiting are asked along (the upkeep
/// asks them there, and the camp is left again), at once when somebody has left it (Gale, told to wait in camp for his hunger: the user's wish,
/// 2026-12-18, "if gale leave fill it up with anyone else fast"). Never in the middle of what is lost once the party leaves (a burning inn, and
/// for a while after), nor where the party goes on alone or unseen. A journey that brought nobody is made again the later the more often that
/// happens, and at once when the party's size has changed since (somebody fell, or came). (The party walked on three strong for
/// hours, a long rest in camp every quarter of an hour the only way to a fourth, 2026-12-18.)
fn fill(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if player.state.in_camp(host) || !may_leave(player, o) {
        return Ok(None);
    }
    // (Asked of the game itself: one who joined a moment ago is on no list of the bot's yet. Jaheira was along, and the party went back to the camp for a fourth, 2026-12-28.)
    let party = super::party(player)?;
    let mut size = party.len();
    for c in crate::play::party::camp_candidates(host, player.story.lead) {
        if size < FULL_PARTY && !party.iter().any(|m| same(m, c)) && player.bridge.in_party(c)? {
            size += 1;
        }
    }
    if size >= FULL_PARTY {
        player.story.roster_of.filled = None;
        return Ok(None);
    }
    if let Some((at, fruitless, was)) = player.story.roster_of.filled {
        if was == size && at.elapsed() < fill_wait(fruitless) {
            return Ok(None);
        }
    }
    if upkeep::lingering(player, host)? {
        return Ok(None);
    }
    let mut waiting = None;
    // (Only those of the company wait in camp. Shadowheart lay on the beach, not asked along yet: the party left it for camp as it woke there, which the story
    // takes for having left her for dead. She was at the grove's gate 340 m off when it came back, and the Dark Urge fell alone to the first two devourers, 2026-12-23.)
    for c in crate::play::party::camp_candidates(host, player.story.lead) {
        if super::company::of_the_team(player, c)? && !player.bridge.in_party(c)? && !player.bridge.is("IsDead", c)? {
            waiting = Some(c);
            break;
        }
    }
    let Some(who) = waiting else { return Ok(None) };
    let step = to_camp(player, screen, o, &Change::In(who.to_string()))?;
    if matches!(step, Some(Step::Acted(_))) {
        let fruitless = player.story.roster_of.filled.filter(|(_, _, was)| *was == size).map_or(0, |(_, n, _)| n + 1);
        log_info!(LOG, "the party is {size} strong: to camp, without a rest, for a companion to ask along");
        player.story.roster_of.filled = Some((Instant::now(), fruitless, size));
    }
    Ok(step)
}

/// Whether the party may leave `o` for a journey to camp: not in the middle of what is lost once it leaves, nor where it goes on alone or unseen.
fn may_leave(player: &Player, o: &Objective) -> bool {
    !(player.story.holding_inn.0 || o.stays || !o.unseen.is_empty() || o.level == super::walkthrough::interlude::INTERLUDE || player.travel.solo)
}

/// Who of those `o` is played with is neither in the party nor at home in the camp, nor on the way there: nobody is fetched for it. (The party went to camp for Karlach, who stood in the
/// sewers, looked for them there, and gave the step up then, 2026-12-30: "a lot of back and forth walking fix it", the user.)
fn astray(player: &mut Player, o: &Objective) -> Result<Option<&'static str>, BridgeError> {
    if player.story.upkeep.on_its_way_out() {
        return Ok(None);
    }
    for who in o.with {
        let away = player.bridge.distance(who, super::walkthrough::WITHERS)?.is_some_and(|d| d > super::walkthrough::THE_CAMP);
        if away && !player.bridge.in_party(who)? {
            return Ok(Some(*who));
        }
    }
    Ok(None)
}

/// Whether Karlach, whom the Dark Urge courts, is to be fetched from camp now: she waits there, out of the party. (She thinks better only of a host she walks
/// with, and has the first act alone to come to 20 of approval, or there is no night with her at the feast, and no "Hot Date".)
fn fetches_her(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let visiting = player.story.roster_of.visit.is_some_and(|t| t.elapsed() < VISIT_EVERY);
    if !may_leave(player, o) || (!visiting && player.story.roster_of.fetched.is_some_and(|t| t.elapsed() < FETCH_EVERY)) {
        return Ok(false);
    }
    Ok(!player.bridge.in_party(KARLACH)? && !player.bridge.is("IsDead", KARLACH)? && !upkeep::lingering(player, host)?)
}

/// Whether `who` walks with the party for a step of the walkthrough alone, one of the usual four waiting in camp meanwhile: the party's level is not theirs. (Gale, two levels behind, was
/// fetched for Balthazar's circle: the party was held to be of his level, a sweep of the prison left at the ninth was taken up again before the circle, and he was sent back for it, the
/// errand undone and two visits to the camp made for nothing, 2026-12-27.)
pub(crate) fn fetched_for_a_step(player: &Player, who: &str) -> bool {
    let Some(host) = player.story.host() else { return false };
    let asked_for = |o: &&Objective| o.with.iter().any(|with| same(with, who));
    !same(host, who) && !walking_with(host, player.story.lead).iter().any(|usual| same(usual, who)) && MAIN_LINE.iter().any(|o| asked_for(&o))
}

/// Those of the `usual` three to be fetched from camp for `o`, which asks for nobody, two of them or more being left there: all of them, but for as many places as those take who came along for a step
/// of their own that is still ahead. None where that is one alone, or it was tried a while ago. (The Emperor's gift was taken round the camp, and the party went on into the third act with the
/// last three it was offered to in place of its best, 2026-12-29.)
fn left_in_camp(player: &mut Player, host: &str, o: &Objective, usual: &[&'static str]) -> Result<Vec<&'static str>, BridgeError> {
    let visiting = player.story.roster_of.visit.is_some_and(|t| t.elapsed() < VISIT_EVERY);
    let tried = !visiting && player.story.roster_of.fetched.is_some_and(|t| t.elapsed() < FETCH_EVERY);
    if tried || !HAD_BACK_IN.contains(&o.level) || !may_leave(player, o) || upkeep::lingering(player, host)? {
        return Ok(Vec::new());
    }
    let party = super::party(player)?;
    // (A grown party of four is as good as another for whatever asks for nobody: the usual three come back in when the camp is slept in. Of 33 visits to the camp in three and a half hours, 25
    // were to change somebody, "reduce all the time wasting walks", the user, 2026-12-30.)
    if party.len() >= FULL_PARTY && player.story.lead.grown_up() {
        return Ok(Vec::new());
    }
    let mut waiting = 0;
    for who in usual {
        waiting += usize::from(!party.iter().any(|m| same(m, who)) && !player.bridge.in_party(who)? && !player.bridge.is("IsDead", who)?);
    }
    if waiting < 2 {
        return Ok(Vec::new());
    }
    // (Reckoned as it will be in the camp: gone there in place of Minsc, the party found that he and Jaheira were called for by a step ahead, changed nobody and left again, twice in five
    // minutes, 2026-12-30.)
    let next_up = called(player, host, o)?;
    let wanted = with_the_called(usual, &next_up);
    let needed = needed_soon(player, host, o)?;
    Ok(if matches!(change(&party, host, &wanted, None, &needed), Some(Change::Out(who)) if needed.iter().any(|n| same(n, &who))) { Vec::new() } else { wanted })
}

/// How many steps of the round ahead are looked over in camp for one that is played with somebody who waits there.
const ROUND_AHEAD: usize = 5;

/// Those the first of the next steps of the round that asks for anybody needs, all of them, who are of the party or wait in camp: brought along on this visit. (Karlach was had back into the party for the
/// night, and forty seconds later the party came back to the camp to change her for Jaheira, whom the next step but one was played with, 2026-12-30.)
fn called(player: &mut Player, host: &str, o: &Objective) -> Result<Vec<&'static str>, BridgeError> {
    let camped = player.state.in_camp(host);
    // (The round is planned step by step in the first act alone: in the others the walkthrough's line tells what comes.)
    let line = crate::play::story::walkthrough::act1::nearest::upcoming(player, o);
    let ahead: Vec<&'static Objective> =
        player.story.explore.nearness.ahead.iter().take(ROUND_AHEAD).copied().chain(line.into_iter().take(ROUND_AHEAD)).filter(|next| next.level == o.level && !next.with.is_empty()).collect();
    for next in ahead {
        if player.story.given_up.contains_key(next.name) || done(player, host, o.level, next)? {
            continue;
        }
        let mut needed = Vec::new();
        for who in next.with {
            let here = player.bridge.in_party(who)? || if camped { player.bridge.distance(host, who)?.is_some_and(|d| d <= CAMP_WIDE) } else { super::company::of_the_team(player, who)? };
            if !same(who, host) && here && !player.bridge.is("IsDead", who)? {
                needed.push(*who);
            }
        }
        if !needed.is_empty() {
            return Ok(needed);
        }
    }
    Ok(Vec::new())
}

/// The `usual` three with those of `who` among them: in place of the last of them, where `who` are none of theirs.
fn with_the_called(usual: &[&'static str], who: &[&'static str]) -> Vec<&'static str> {
    let others: Vec<&'static str> = who.iter().filter(|w| !usual.iter().any(|u| same(u, w))).copied().take(usual.len()).collect();
    // (One of the usual three who is called too is not among those who make room.)
    let (first, last): (Vec<&'static str>, Vec<&'static str>) = usual.iter().partition(|u| who.iter().any(|w| same(u, w)));
    let kept: Vec<&'static str> = first.into_iter().chain(last).take(usual.len() - others.len()).collect();
    usual.iter().filter(|u| kept.contains(u)).copied().chain(others).collect()
}

/// Whom the next few objectives after `o` that ask for anybody need, those neither done nor given up.
fn needed_soon(player: &mut Player, host: &str, o: &Objective) -> Result<Vec<&'static str>, BridgeError> {
    // (Those before it in the line are looked at too, the nearest to it first: a side matter is taken up in passing, before a step of the line
    // that stands above it. Karlach was left in camp for Gale between Gortash's fall and his stone, which is had with her by him, and fetched
    // again a minute later, 2026-12-23.)
    let at = MAIN_LINE.iter().position(|m| m.name == o.name).unwrap_or(0);
    let asks = |m: &&Objective| m.level == o.level && !m.with.is_empty();
    let after = MAIN_LINE.iter().skip(at + 1).filter(asks).take(SOON);
    let before = MAIN_LINE[..at].iter().rev().filter(asks).take(SOON);
    // (And those put off for a journey: they come as soon as what lies near is done.)
    let put_off: Vec<&'static str> = player.story.waypoints.owed.waiting().collect();
    let owed = MAIN_LINE.iter().filter(asks).filter(|m| put_off.contains(&m.name));
    let mut needed = Vec::new();
    for next in after.chain(before).chain(owed) {
        if !player.story.given_up.contains_key(next.name) && !done(player, host, o.level, next)? {
            needed.extend(next.with.iter().copied());
        }
    }
    needed.extend(called(player, host, o)?);
    Ok(needed)
}

/// Looks whether the change asked for has come about: the step while it is waited for, None once it has or is to be asked again.
fn answered(player: &mut Player, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Some((asked, at)) = player.story.roster_of.asked.clone() else { return Ok(None) };
    let (who, came) = match &asked {
        Change::Out(who) => (who, !player.bridge.in_party(who)?),
        Change::In(who) => (who, player.bridge.in_party(who)?),
    };
    if !came && at.elapsed() < ANSWERS && player.story.dialog_seen.is_none_or(|seen| seen <= at || seen.elapsed() < Duration::from_secs(1)) {
        return Ok(Some(Step::Waited(format!("{who} is asked"))));
    }
    if came {
        log_info!(LOG, "{}: {who} {}", o.name, if matches!(asked, Change::Out(_)) { "stays in camp" } else { "comes along" });
        player.story.party = None;
    }
    player.story.roster_of.asked = None;
    if player.story.errand == Some(STAYS) || player.story.errand == Some(RECRUIT) {
        player.story.errand = None;
    }
    Ok(None)
}

/// The step the party has come to the camp for, to fetch who it needs or to make room for them: None out of the camp.
pub(super) fn in_camp_for(player: &Player, host: &str) -> Option<&'static str> {
    player.story.roster_of.visit_for.filter(|_| player.state.in_camp(host))
}

/// Goes to camp for the change `next`; None where the game lets nobody go there from here now (the party goes on, and it is asked again).
fn to_camp(player: &mut Player, screen: &Screen, o: &Objective, next: &Change) -> Result<Option<Step>, BridgeError> {
    if player.story.roster_of.visit.is_some_and(|t| t.elapsed() < VISIT_EVERY) {
        return Ok(Some(Step::Waited(format!("{}: on the way to camp", o.name))));
    }
    // (Not with somebody lying down in the world: the party that goes to camp leaves them there, and the helping hand, asked for from camp, reaches nobody.
    // Two of the four were left so after the fight in Gortash's office, and the other two tried forty times to help them, 2026-12-21.)
    if super::sides::someone_at_no_hp(player)? {
        return Ok(None);
    }
    if screen.named("GoToCampItem").is_none_or(|n| n.enabled == Some(false)) || !upkeep::click(player, screen, "GoToCampItem")? {
        return Ok(None);
    }
    let (Change::Out(who) | Change::In(who)) = next;
    log_info!(LOG, "{}: to camp, {} of {who}", o.name, if matches!(next, Change::Out(_)) { "to make room in place" } else { "for the company" });
    player.story.roster_of.visit = Some(Instant::now());
    player.story.roster_of.visit_for = Some(o.name);
    player.story.roster_of.asks.clear();
    player.travel.walk = None;
    Ok(Some(Step::Acted(format!("{}: to camp for who it needs", o.name))))
}

#[cfg(test)]
mod tests {
    use super::super::walkthrough::{ASTARION, JAHEIRA, KARLACH, MINSC};
    use super::*;

    /// The host of these tests.
    const TAV: &str = "ad589514-3a4f-52c5-5d6f-a2f002b6a086";

    /// A party of the host and these.
    fn of(members: &[&str]) -> Vec<String> {
        std::iter::once(TAV).chain(members.iter().copied()).map(str::to_string).collect()
    }

    #[test]
    fn who_the_round_s_next_step_needs_comes_along_in_the_last_place() {
        assert_eq!(with_the_called(&[LAEZEL, GALE, KARLACH], &[JAHEIRA]), [LAEZEL, GALE, JAHEIRA]);
        assert_eq!(with_the_called(&[LAEZEL, GALE, KARLACH], &[GALE]), [LAEZEL, GALE, KARLACH], "one of them already");
        assert_eq!(with_the_called(&[LAEZEL, GALE, KARLACH], &[JAHEIRA, KARLACH]), [LAEZEL, KARLACH, JAHEIRA], "nor does Karlach make room, called herself");
        assert_eq!(with_the_called(&[LAEZEL, GALE, KARLACH], &[JAHEIRA, MINSC]), [LAEZEL, JAHEIRA, MINSC], "both the Guild's stand is made with");
        assert_eq!(with_the_called(&[LAEZEL, GALE, KARLACH], &[]), [LAEZEL, GALE, KARLACH]);
    }

    #[test]
    fn who_is_needed_for_the_next_steps_keeps_a_place_of_the_usual_three() {
        let party = of(&[ASTARION, JAHEIRA, LAEZEL]);
        assert_eq!(change(&party, TAV, &[LAEZEL, GALE], None, &[ASTARION]), Some(Change::Out(JAHEIRA.to_string())), "Astarion stays for his locks");
    }

    #[test]
    fn karlach_goes_to_the_last_battle_in_gale_s_place() {
        let wyll = crate::play::story::walkthrough::WYLL;
        assert_eq!(for_the_brain(&[SHADOWHEART, LAEZEL, GALE], wyll), vec![SHADOWHEART, LAEZEL, KARLACH]);
        assert_eq!(for_the_brain(&[SHADOWHEART, LAEZEL, GALE], KARLACH), vec![SHADOWHEART, LAEZEL, GALE], "she leads it herself");
        assert_eq!(for_the_brain(&[SHADOWHEART, LAEZEL, KARLACH], GALE), vec![SHADOWHEART, LAEZEL, KARLACH]);
    }

    #[test]
    fn a_journey_to_camp_that_brought_nobody_is_made_again_the_later_the_more_often() {
        assert_eq!(fill_wait(0), Duration::from_secs(4 * 60));
        assert_eq!(fill_wait(1), Duration::from_secs(8 * 60));
        assert_eq!(fill_wait(3), Duration::from_secs(32 * 60));
        assert_eq!(fill_wait(40), fill_wait(3), "never longer than that");
    }

    #[test]
    fn each_is_told_to_stay_and_to_come_in_the_games_own_words() {
        let said = |wishes: &[&str], lines: &[&str]| {
            let offered: Vec<_> = lines.iter().zip(0..).map(|(t, id)| crate::play::dialog::Answer { id, text: format!("{}. {t}", id + 1) }).collect();
            crate::play::dialog::choose(&offered, wishes, &[])
        };
        for line in [
            "You'll need to stay behind in camp for now.",
            "You heard me.",
            "I need you to stay at the camp for a while.",
            "Please just stay at the camp.",
            "Go to camp and wait for me there.",
            "Don't question me. Return to camp.",
            "I'd like you to wait in the camp for now.",
            "Remain here. I'll come for you if I need to.",
            "We should journey separately for now. I'll look for you here if I need you again.",
            "I'm sure.",
            "Wait for me in camp.",
            "I'm certain. I'll find you in camp when I need you.",
            "We need to part ways for the moment. I'll see you back here.",
            "I am.",
            "Perhaps we'll travel together again later.",
            "I need you to remain at camp for now.",
            "I'll find you when I need you.",
            "I don't need you right now. I'll meet you back at camp.",
            "Go on. I'll meet up with you later.",
        ] {
            assert_eq!(said(STAYS, &["Actually, never mind. We should stay together.", line]), Some(1), "{line}");
            assert_eq!(said(&[], &[line, "How are you feeling?"]).filter(|i| *i == 0 && crate::play::dialog::PARTING.iter().any(|p| line.to_lowercase().contains(p))), None, "{line}: never unasked");
        }
        for line in ["Come on, we're heading out.", "I need you in my party. Will you travel with us?", "I'd like you to join me.", "Join me.", "I need you by my side.", "Follow me."] {
            assert_eq!(said(RECRUIT, &["How are you feeling?", line]), Some(1), "{line}");
        }
    }

    #[test]
    fn one_makes_room_and_the_one_needed_comes_along() {
        let usual = of(&[SHADOWHEART, LAEZEL, GALE]);
        assert_eq!(change(&usual, TAV, &[ASTARION], None, &[]), Some(Change::Out(GALE.into())));
        assert_eq!(change(&usual, TAV, &[ASTARION], None, &[GALE]), Some(Change::Out(LAEZEL.into())), "whom the next step needs stays");
        assert_eq!(change(&of(&[SHADOWHEART, LAEZEL]), TAV, &[ASTARION], None, &[]), Some(Change::In(ASTARION.into())));
        assert_eq!(change(&of(&[SHADOWHEART, LAEZEL, ASTARION]), TAV, &[ASTARION], None, &[]), None);
        assert_eq!(change(&usual, TAV, &[GALE, ASTARION], None, &[]), Some(Change::Out(LAEZEL.into())), "nobody needed is sent off");
    }

    #[test]
    fn the_one_the_dark_urge_courts_makes_room_for_nobody() {
        let walking = of(&[SHADOWHEART, LAEZEL, KARLACH]);
        assert_eq!(change(&walking, TAV, &[JAHEIRA], Some(KARLACH), &[]), Some(Change::Out(LAEZEL.into())));
        assert_eq!(change(&of(&[SHADOWHEART, JAHEIRA, KARLACH]), TAV, &[SHADOWHEART, LAEZEL, KARLACH], Some(KARLACH), &[]), Some(Change::Out(JAHEIRA.into())), "and the usual are had back");
        assert_eq!(change(&walking, TAV, &[JAHEIRA], None, &[]), Some(Change::Out(KARLACH.into())), "of another lead's party she is a stand-in");
    }

    #[test]
    fn a_stand_in_goes_before_the_usual_three_who_are_had_back() {
        let lent = of(&[SHADOWHEART, LAEZEL, ASTARION]);
        assert_eq!(change(&lent, TAV, &[KARLACH, JAHEIRA], None, &[]), Some(Change::Out(ASTARION.into())));
        assert_eq!(change(&lent, TAV, &[SHADOWHEART, LAEZEL, GALE], None, &[]), Some(Change::Out(ASTARION.into())));
        assert_eq!(change(&of(&[SHADOWHEART, LAEZEL]), TAV, &[SHADOWHEART, LAEZEL, GALE], None, &[]), Some(Change::In(GALE.into())));
    }
}
