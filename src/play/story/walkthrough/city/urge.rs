//! A campaign led by the Dark Urge: how it is told, whom it walks with, and the steps only it has. (What is said in its talks is in `dialog::urge`.)
//!
//! The four achievements no other lead of the bot's gets ("Embrace Your Urge", "Sins of the Father", "Hot Date" and, on Tactician, "Critical Hit") are to be had in one such
//! campaign, in this order: Karlach courted from the tieflings' celebration on, her engine mended twice by Dammon, the night by the fire in the cursed lands that makes them
//! partners (Act2_CAMP.txt, `NIGHT_Karlach_TheForgingOfTheHeart`), the night at the town from the Lower City's camp (Act3b_Camp.txt, `NIGHT_Karlach_ANightAtTheTown`), then
//! Orin, the father's gift, and the brain claimed for him. With the gift taken the story itself takes from the party whoever will not have it
//! (LOW_BhaalTemple_PostBattleDarkUrge_Acceptance: Jaheira and Minsc come back with the Harpers to kill the host, whatever is said), and no save has them back.

use std::sync::{Mutex, PoisonError};

use serde_json::{json, Value};

use super::super::act1::side::{boosters, cellar, hidden, zhent};
use super::super::act1::{LEADERS_DEAD, ZEVLOR};
use super::super::act2;
use super::super::curse;
use super::super::interlude::INTERLUDE;
use super::super::progress::{done, guest, open, party_at_least, ACT_TWO_LEVEL};
use super::super::quests::HEART_TWO;
use super::super::{plain, Done, Goal, Objective, KARLACH, MAIN_LINE};
use super::{questing, road};
use crate::bridge::osi::{flat_distance, guid};
use crate::bridge::BridgeError;
use crate::play::story::{explore::areas, target, NULL_GUID};
use crate::play::Player;

/// The tag the game puts on whoever plays the Dark Urge, whatever shape they are in (GLO_Origin_DarkUrge.txt: `DB_ORI_DarkUrge`).
const REALLY_DARK_URGE: &str = "REALLY_DARK_URGE_cd611d7d-b67d-42b4-a75c-a0c6091ef8a2";
/// Set once the Dark Urge has taken Bhaal's gift.
pub(super) const FATHER_ACCEPTED: &str = "ORI_DarkUrge_State_BhaalAccepted_904c45e0-bb06-40ed-b5d7-4f1c851b9d86";
/// Set once it has refused it (and died of it, and been woken): neither achievement of the two is to be had any more.
pub(in crate::play::story::walkthrough) const FATHER_REFUSED: &str = "ORI_DarkUrge_State_BhaalResisted_74944ac3-1ea0-4eae-9653-1f1319f8646b";
/// Set once Orin has struck the Dark Urge down in their duel: the father has nothing but contempt for it then.
pub(in crate::play::story::walkthrough) const BEATEN_BY_ORIN: &str = "LOW_BhaalTemple_State_DUDefeatedByOrin_a09d2272-853e-4d46-a7de-27c8f2f9895c";

/// Set on the host once Karlach and it are courting.
pub(in crate::play::story::walkthrough) const COURTING: &str = "ORI_State_DatingKarlach_f24c3f3e-7287-4908-84bf-ba314921f5ee";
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
    /// whether the campaign is played for its quests, another than the Dark Urge leading it (see [`questing`])
    pub(crate) quests: bool,
    /// whether every part of the land the party is in is walked over, once its quests are done: every land's where that was wished for, and the first act's in every campaign played for its
    /// quests
    pub(crate) everywhere: bool,
    /// whether the first act's lands come before all else of the second's (see [`act2::ACT_ONE_FIRST`])
    pub(crate) act_one_first: bool,
    /// whether it has taken Bhaal's gift: Jaheira and Minsc are its enemies from then on, and whoever leaves it is not had back
    pub(crate) accepted: bool,
    /// whether it leads and the Gauntlet of Shar's trials are won
    pub(crate) trials: bool,
    /// the level of the least member of the party (a guest for an errand left out), told only where the Dark Urge leads or the quests do, 0 elsewhere
    pub(crate) level: i64,
}

/// The level the first two acts are to give a Dark Urge's party: until it is had, what pays in the cursed lands is gone for ("scan through act 1 and 2 for exp to hit level 8", the
/// user, 2026-12-24, with 1,300 experience to go); from then on the straight road is all that is left.
const GROWN: i64 = 8;

/// The level Moonrise's prison is gone into at by a party the Dark Urge leads that has won the Gauntlet's trials.
const PRISON_AT_LAST: i64 = 7;

/// The gates of the third act start at this level: the Lower City's.
const LAST_GATES: i64 = 10;
/// The level the brain asks for in full, the last there is.
const TWELFTH: i64 = 12;

impl Lead {
    /// Whether the party has grown as far as there is to grow, in a campaign played for its quests: no body, crate or trap off its way is worth a step of it any more. ("help reduce all the
    /// roaming around make it more efficient", the user, 2026-12-28: two metres of every five walked before the last battle were over ground just walked.)
    pub(crate) fn grown_up(self) -> bool {
        self.quests && self.level >= TWELFTH
    }

    /// The level a gate that asks for `level` asks of the party. The Dark Urge's goes through the third act's a level short: into the city at 9, to the tribunal at 10, to Orin and the
    /// after ("now focus on the 2 steam achievements for this playthrough", the user, 2026-12-24). The eleventh level has the fighter's third blow and the casters' sixth circle; the
    /// twelfth would cost 24,000 experience more for little else, and Ketheric fell to this party at the first try, a level short as well. But once the father's gift is taken the brain alone
    /// is left, which was beaten at the twelfth both times: "why not farm a bit more exp?" (the user, the same day, with 10,000 to go).
    pub(crate) fn asked(self, level: i64) -> i64 {
        if self.urge && level >= LAST_GATES && !(self.accepted && level >= TWELFTH) {
            level - 1
        } else {
            level
        }
    }

    /// Up to which level the areas of `land` are open to a party of level `level`: a level more in the Lower City, for the same reason.
    pub(crate) fn reach(self, land: &str, level: i64) -> i64 {
        level + i64::from(self.urge && land == "CTY_Main_A")
    }

    /// The level Moonrise's prison asks of the party, and the pool to the Shadowfell after it. It is [`act2::PRISON_LEVEL`], and that experience comes from the first act's quests; but the Dark Urge's party left those at level
    /// 6 on purpose ("let the ceiling be 6 for now", the user, 2026-12-23), has nothing to go back for, and comes from the Gauntlet's trials at 7, 5,000 short of the next: it
    /// goes in then ("rescue her first then fight", the user, the same day). The guards are of level 8 with 40 to 49 hit points, and bring a good part of the level themselves.
    pub(crate) fn prison_level(self) -> i64 {
        if self.trials {
            PRISON_AT_LAST
        } else {
            act2::PRISON_LEVEL
        }
    }
}

/// Set once the brain is told to die, by whoever leads: for the Dark Urge that has taken its father's gift, the end that "Sins of the Father" is lost by.
const BRAIN_TOLD_TO_DIE: &str = "ORI_DarkUrge_State_GoMadEnding_a0bea44c-be8a-26e4-ded5-c6c5827d4190";

/// Set once the father's gift is missed for good: the last of the party out of the temple with Orin dead and her cultists not, or the Dark Urge struck down or away as he came
/// (Act3b_LOW_BhaalTemple.txt).
const GIFT_MISSED: &str = "ORI_DarkUrge_State_MissedTempleFinale_640cb288-0b40-434a-b13c-0c871d931bcc";

impl Lead {
    /// What is taken back in the step `o` beside its own `undo`: for the Dark Urge in the city, the father's gift missed; for the one that has taken it, the brain destroyed in the last
    /// battle and not claimed. ("make sure that the 2 steam achievements must be obtained in this round", the user, 2026-12-24.)
    pub(crate) fn lost_by(self, o: &Objective) -> &'static [&'static str] {
        match (self.accepted, o.level) {
            (true, "END_Main") => &[BRAIN_TOLD_TO_DIE],
            (false, "CTY_Main_A") if self.urge => &[GIFT_MISSED, FATHER_REFUSED],
            _ => &[],
        }
    }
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
/// for one who fights with a weapon, and shot its crossbow through every fight of the prologue, no spell cast, 2026-12-23.) Not while it is the Slayer, who casts nothing.
pub(crate) fn sorcerer(who: &str) -> bool {
    is(who) && !crate::play::combat::shaped()
}

/// Whether `who` is the Dark Urge leading the campaign under way, in whatever shape.
pub(crate) fn is(who: &str) -> bool {
    URGE.lock().unwrap_or_else(PoisonError::into_inner).as_deref().is_some_and(|urge| urge == guid(who))
}

/// What there is to know of the lead now.
pub(crate) fn look(player: &Player) -> Result<Lead, BridgeError> {
    let urge = leads(player)?;
    *URGE.lock().unwrap_or_else(PoisonError::into_inner) = player.story.host().filter(|_| urge).map(|host| guid(host).to_string());
    let quests = !urge && player.questing.on;
    let mut level = 0;
    if urge || quests {
        // (Not of what they have summoned, which the game counts among the player's characters. Nor of whoever of the story's own follows the party a while: with Toobin along, of the tenth level,
        // that of the twelfth was held to be of the tenth, and left the Foundry one word short of its end to explore the city, 600 m there and back: "a lot of walking back forth fix it", the
        // user, 2026-12-31.)
        for member in player.story.host().map(str::to_string).into_iter().chain(player.story.companions()) {
            if guest(&member) || crate::play::story::roster::fetched_for_a_step(player, &member) || !player.bridge.in_party(&member)? {
                continue;
            }
            let of = player.bridge.level(&member)?.unwrap_or(0);
            level = if level == 0 { of } else { level.min(of) };
        }
    }
    let act_one_first = quests && player.story.given_up.contains_key(act2::ACT_ONE_FIRST);
    Ok(Lead {
        urge,
        quests,
        // (The first act's lands whole on the first way through them; back there for its last quests, only what lies near: "faster finish it dont just roam around", the user, 2026-12-31.)
        everywhere: !urge && (player.questing.everywhere.0 || quests && !act_one_first && player.state.level.as_deref().is_some_and(|land| super::super::progress::act_of(land) == 1)),
        act_one_first,
        accepted: urge && player.bridge.flag(FATHER_ACCEPTED, NULL_GUID)?,
        trials: urge && player.bridge.flag(act2::NIGHTSONG_OPEN, NULL_GUID)?,
        level,
    })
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

/// The first act's steps that bring Karlach into the party and win her over, in their order: 20 of her approval are in the infernal iron of the Blighted Village's cellar,
/// brought to Dammon with her there and talked of with her afterwards, and he is in the grove only until the tieflings' feast.
const TO_HER: [&str; 5] = [
    "strike down the false paladins at the tollhouse",
    "recruit Karlach",
    "take the masterwork cellar's key",
    "take the infernal iron from the smith's cellar",
    "have Dammon mend Karlach's engine in the grove",
];
/// The first act's steps from there to the night she asks for, in their order: Volo out of his cage, the goblins' three leaders, the druid they hold, the grove's thanks (Zevlor's
/// talk is what readies the tieflings' feast: no night before it is one), and the night itself.
const TO_THE_FEAST: [&str; 13] = [
    "hear Volo out on the goblins' stage",
    "enter the goblins' temple",
    "talk Volo's guard into giving him up",
    "go to Volo's cage",
    "see Volo out of his cage",
    "strike down the goblins' priestess",
    "strike down the drow who leads the goblins",
    "win Karlach over before the last of the goblins' leaders falls",
    "strike down the goblins' war chief",
    "free the druid Halsin",
    "leave the goblins' temple",
    "be asked to the tieflings' feast",
    "sleep for the night of the tieflings' feast",
];
/// The iron for the second mending of her engine, at Last Light, which the nights with her hang on: fetched before the first act's side matters once she is courted.
const FOR_HER_HEART: &str = "take the infernal iron out of the war chief's hoard";
/// How far off the place of a quest's step under way must be for it to be left for the way to Karlach, in metres.
const NOT_BEGUN: f64 = 150.0;

/// What a campaign the Dark Urge leads does in the wild country before anything else once the party is strong enough for it: the way to Karlach. (She asks for the night of
/// the tieflings' feast only of a host she thinks well of, 20 at least, and what she thinks is made of what is said and done with her by. Left to the nearest-first order
/// she came along once the grove and the goblins' road were all talked through, and "Hot Date" would have hung on what was left, 2026-12-23. "make sure this round focus
/// on all remaining steam achievements", the user.) A quest's step under way is ended first; the roaming is left for it, and so is a side matter still a long walk off (with
/// Karlach in the party and her iron two minutes away, the party set out on the 800 m down to the Underdark's outpost).
pub(in crate::play::story::walkthrough) fn pressing(player: &mut Player, host: &str, level: &str) -> Result<Option<&'static Objective>, BridgeError> {
    if level != "WLD_Main_A" || !player.story.lead.urge {
        return Ok(None);
    }
    if let Some(under_way) = player.story.current() {
        if !TO_HER.contains(&under_way.name) && !TO_THE_FEAST.contains(&under_way.name) && under_way.name != FOR_HER_HEART && !may_be_left(player, host, under_way)? {
            return Ok(None);
        }
    }
    for name in TO_HER {
        let Some(step) = MAIN_LINE.iter().find(|o| o.name == name) else { continue };
        if player.story.given_up.contains_key(name) || done(player, host, level, step)? {
            continue;
        }
        // (No place is gone to below its level, for her neither.)
        let places: Vec<&'static str> = target(&step.goal).into_iter().collect();
        let waits = areas::waits(player, level, step.name, &places)?;
        return Ok(if !waits && open(player, host, level, step)? { Some(step) } else { None });
    }
    if let Some(step) = to_the_feast(player, host, level)? {
        return Ok(Some(step));
    }
    let iron = MAIN_LINE.iter().find(|o| o.name == FOR_HER_HEART).filter(|_| !player.story.given_up.contains_key(FOR_HER_HEART));
    let Some(iron) = iron else { return Ok(None) };
    let owed = player.bridge.flag(COURTING, host)? && !done(player, host, level, iron)? && open(player, host, level, iron)?;
    Ok(owed.then_some(iron))
}

/// Whether the campaign goes by the step `o`: a Dark Urge's explores no land for its own sake, "character is wasting time walking around help focus on hot date achievements" (the
/// user, 2026-12-23, with 380 places of the wild country to go). The quests and their fights take it everywhere that counts, and have the experience. (But for the night
/// between the second act and the third, whose one walk leads to the campfire, and for one taken up for want of anything else: it goes on.)
pub(in crate::play::story) fn goes_by(player: &Player, o: &Objective) -> bool {
    let under_way = player.story.current().is_some_and(|current| current.name == o.name);
    // (Not the journey a gate itself sends the party on for a quest left open in the first act's lands: gone by, the party stood at the Nightsong's door with nothing to do and the quest
    // held for, 2026-12-25.)
    let sent = o.name == act2::TRIP && !player.story.explore.visits.reopen.1.is_empty();
    if !under_way && !sent && questing::goes_by(player.story.lead, o) {
        return true;
    }
    player.story.lead.urge
        && !under_way
        && !(FARMED.contains(&o.name) && player.story.lead.level < NINTH)
        && (roams(o)
            || FARMED.contains(&o.name)
            || for_its_own_sake(o)
            || strays(o) && (player.story.lead.level >= GROWN || !PAYS.contains(&o.name))
            || TRIPS_BACK.contains(&o.name)
            || LITTLE.contains(&o.name)
            || LET_BE.iter().any(|line| line.iter().any(|m| m.name == o.name))
            || road::left(player.story.lead, o))
}

/// Whether `o` is a place of the first act gone to for nothing but to have been there: another camp's ground, or a waypoint no quest is near (1,242 m on foot to the Whispering Depths, to
/// camp there, 2026-12-23). The two on the way to Grymforge are found: the party goes back and forth by them.
pub(super) fn for_its_own_sake(o: &Objective) -> bool {
    o.level == "WLD_Main_A" && (matches!(o.goal, Goal::Camp(_)) || matches!(o.done, Done::Waypoint(name) if !["Underdark - Beach", "Underdark - Grymforge"].contains(&name)))
}

/// Whether `o` takes the party off the road through the cursed lands: the hunts for what is left standing in them, the traders, the waypoints and the errands of [`STRAYS`]. From the
/// Gauntlet it walked half a kilometre for the meenlocks under the Last Light Inn, 63 sacks and bottles by the way: "character roaming around fix it" (the user, 2026-12-23).
/// The road itself has the experience: Minthara's torturers, the prison's and the docks' guards, the storming of the towers and the colony.
fn strays(o: &Objective) -> bool {
    let errand = o.optional && (matches!(o.goal, Goal::Hunt | Goal::Shop(_) | Goal::Prizes) || matches!(o.done, Done::Waypoint(_)) || STRAYS.contains(&o.name));
    // (The lifting of the curse too, whose steps the line does not call optional: Halsin is of the party's company without it. It set out for his portal, 560 m, 2026-12-24.)
    o.level == "SCL_Main_A" && (errand || curse::LINE.iter().any(|step| step.name == o.name))
}

/// What of it is gone for all the same while the party is short of [`GROWN`], as the experience of it is a good part of a level and none of it far from a waypoint (bg3.wiki "Experience", for
/// each of the party: 90 a head at level 6, 110 at level 7): the hunt, which finds the seven meenlocks under the Last Light Inn (630), and the vines that lie in wait south of the battlefield.
/// The six justiciars of the Gauntlet's library (660) are met on the way to the Spear of Night. (The first act's enemies left pay 20 to 75 a head: they are not gone back for.)
const PAYS: [&str; 2] = ["hunt down what is left in the shadow-cursed lands", act2::VINES];

/// The level Moonrise, its prison and the colony are farmed for ([`FARMED`]), which the road to Baldur's Gate asks.
const NINTH: i64 = 9;

/// The steps that walk Moonrise Towers, its prison and the colony under it to the last corner and strike down what is left there: done by the Dark Urge's party too, "make sure these places
/// are fully farmed for exp so that character can hit level 9" (the user, 2026-12-24, with 9,900 experience to go: the towers' and the prison's guards and beasts hold about 5,500 of it, the
/// colony 7,000, a head paying by the area's level, 8, whatever its own). With the level had, what is left of them is let be: it was, 2026-12-24 09:41, two beasts under the prison.
const FARMED: [&str; 6] = [
    "strike down the last necromites in Moonrise's prison",
    "clear Moonrise Towers of what is left",
    "explore all of the mind flayer colony",
    "clear the colony's top level of what is left",
    "explore all of Moonrise's prison",
    "clear Moonrise's prison of what is left",
];

/// The errands of the cursed lands that bring neither an ally nor an achievement.
const STRAYS: [&str; 25] = [
    act2::VINES,
    "find Arabella's parents in the House of Healing",
    "tell Arabella in camp her parents are dead",
    "fight Malus Thorm in the House of Healing",
    "take Art Cullagh's lute from the House of Healing",
    "wake Art Cullagh with his lute",
    "tell Halsin of the Flaming Fist at the Last Light Inn",
    "bring Halsin to Art Cullagh",
    "open the Masons' Guild's hidden wall",
    "open the Masons' Guild's inner wall",
    "read the masons' log in their hidden cellar",
    "take the Masons' treasure map",
    "go to the spot the Masons' map marks in Moonrise's cellar",
    "break the hidden wall in Moonrise's cellar",
    "open the door under the Ketheric statue",
    "go down into the Sharran sanctuary",
    "honour the sanctuary's three statues",
    "take the Shar altar's blessing",
    "help the Harper scouts against the shadows",
    "hear the Harper scouts after the fight",
    "face the toll collector of Reithwin",
    "hear He Who Was out",
    "take the Harpers' ledger from The Waning Moon",
    "hand He Who Was the ledger and judge Madeline",
    "take Mol's eyepatch from the necromancer's laboratory",
];

/// The journeys back from the cursed lands to the first act's, for its quests left, its areas not seen and the experience it holds: what is left there was gone by on purpose (set
/// out on the moment the Last Light Inn was entered, with Dammon thirty metres off and the iron for Karlach's heart in hand, 2026-12-23), and is gone by there too ([`left`]).
const TRIPS_BACK: [&str; 4] = [act2::QUESTS_TRIP, act2::TRIP, act2::FARM_TRIP, act2::CAPTIVES_TRIP];

/// Errands of the Underdark that take the party across it and back for next to no experience. The blooms and the Arcane Tower they open above all: whoever carries one stands in an
/// antimagic field, and nobody about can cast (`pack::blooms`; "there is antimagic field debuff fix it", the user, 2026-12-23).
const LITTLE: [&str; 24] = [
    "shoot down the turret on the way to the Arcane Tower",
    "shoot down the turret by the Arcane Tower's entrance",
    "shoot down the first turret in the Arcane Tower's hall",
    "shoot down the second turret in the Arcane Tower's hall",
    "take a Sussur bloom from the Arcane Tower's garden",
    "take the other Sussur bloom from the Arcane Tower's garden",
    "wake the Arcane Tower's generator with a Sussur bloom",
    "pick the Tongue of Madness on the Arcane Tower's first floor",
    "pick the Tongue of Madness in the Arcane Tower's basement",
    "pick the Timmask spore on the Arcane Tower's first floor",
    "pick the Timmask spore in the Arcane Tower's basement",
    "read the play on the Arcane Tower's upper floor",
    "answer the Arcane Tower's automaton with the play's line",
    "read the poem of secrets on the Arcane Tower's second floor",
    "ask Bernard for the ring of the Arcane Tower's lift",
    "open Lenore's chest on the Arcane Tower's hidden floor",
    "hear Derryth Bonecloak out on her husband",
    "tell Derryth Bonecloak that Baelen is dead",
    "have Blurg send for Omeluum, the mind flayer of the Society",
    "let Omeluum search the tadpole",
    "give Omeluum his mushrooms and drink his draught",
    "ask Omeluum for the Ring of Mind-Shielding",
    "camp in Grymforge",
    "take the Dark Justiciar's diary in Grymforge",
];

/// What of the first act is done though the party has the level to leave it: the steps that bring an ally to the camp, or keep one alive (the gnomes under Nere's rubble, Barcus among them).
const FOR_ALLIES: [&str; 13] = [
    "sail out on the Underdark's dark lake",
    "sail on to the duergar's shore",
    "take up the duergar elder's offer",
    "press the hidden button in Grymforge's old refectory",
    "talk the runaway gnome Philomeen out of her runepowder",
    "take the first satchel of smokepowder",
    "take the second satchel of smokepowder",
    "break the cave-in over Nere",
    "stand against Nere for the gnomes",
    "have the gnomes set free",
    "send Barcus to the camp",
    "ask the owlbear's cub to the camp from the goblins' pen",
    "rest the nights the owlbear's cub comes to the camp",
];

/// Whether the party a Dark Urge leads has all the level the first act is to give it: the sixth, which is the way down's gate and no more is stayed for ("if really clear act 1
/// 100% can even hit level 7, let the ceiling be 6 for now", the user, 2026-12-23).
pub(in crate::play::story::walkthrough) fn enough(player: &mut Player, level: &str) -> Result<bool, BridgeError> {
    Ok(player.story.lead.urge && FIRST_ACT.contains(&level) && party_at_least(player, ACT_TWO_LEVEL)?)
}

/// The first act's lands.
const FIRST_ACT: [&str; 2] = ["WLD_Main_A", "CRE_Main_A"];

/// Whether `o` is left once the party has [`enough`]: the side matters, the hunts and the shops, but for what is under way and what an ally hangs on.
pub(in crate::play::story::walkthrough) fn left(player: &Player, o: &Objective) -> bool {
    if matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes) {
        return true;
    }
    let under_way = player.story.current().is_some_and(|current| current.name == o.name);
    o.optional && !under_way && !o.passage && !o.stays && !FOR_ALLIES.contains(&o.name)
}

/// The first act's errands that bring neither an ally nor experience to speak of: caches, books and trinkets a walk away each.
const LET_BE: [&[Objective]; 6] = [boosters::LINE, cellar::LINE, zhent::LINE, hidden::forest::LINE, hidden::deep::LINE, hidden::deep::REPORT];

/// Whether the step `o` is a walk over a land for what is unseen of it, and nothing in the story hangs on it.
fn roams(o: &Objective) -> bool {
    o.goal == Goal::Explore && o.level != INTERLUDE
}

/// The next step to the night of the tieflings' feast, until she is courted or they are gone. (Her engine mended, the party went on by the nearest-first order: over the land for
/// what was unseen, half a kilometre to the hag's door and back, and from the goblins' own yard back to the grove's traders. "character is wasting time walking around help focus
/// on hot date achievements", the user, 2026-12-23.) A side matter not open yet, or that waits for its area's level, holds up nothing.
fn to_the_feast(player: &mut Player, host: &str, level: &str) -> Result<Option<&'static Objective>, BridgeError> {
    if player.bridge.flag(TIEFLINGS_GONE, crate::play::story::NULL_GUID)? || player.bridge.flag(COURTING, host)? {
        return Ok(None);
    }
    for name in TO_THE_FEAST {
        let Some(step) = MAIN_LINE.iter().find(|o| o.name == name) else { continue };
        if player.story.given_up.contains_key(name) || done(player, host, level, step)? {
            continue;
        }
        let places: Vec<&'static str> = target(&step.goal).into_iter().collect();
        if !areas::waits(player, level, step.name, &places)? && open(player, host, level, step)? {
            return Ok(Some(step));
        }
        if !step.optional {
            return Ok(None);
        }
    }
    Ok(None)
}

/// Whether the step under way may be left for the way to Karlach: the roaming always, a side matter while the party is far from where it is done.
fn may_be_left(player: &Player, host: &str, step: &Objective) -> Result<bool, BridgeError> {
    if matches!(step.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes) {
        return Ok(true);
    }
    if !step.optional || step.stays || step.passage {
        return Ok(false);
    }
    let Some(what) = target(&step.goal) else { return Ok(false) };
    let far = match (player.bridge.position(host)?, player.bridge.position(what)?) {
        (Some(from), Some(at)) => flat_distance(from, at) > NOT_BEGUN,
        _ => false,
    };
    Ok(far)
}

/// The feast the tieflings give in the party's camp for the goblins' end (Act1_CAMP_GoblinHuntCelebration.txt: a night that comes only once their leader has spoken of it), where
/// Karlach asks the one she likes for the night. Slept for before anything else is done, by the Dark Urge alone ([`liked`]: more than she can think of anybody, but where she is
/// courted, or the lead is another): the tieflings take the road the morning after, and with them gone and nothing said the save before is loaded.
pub(in crate::play::story::walkthrough) const FEAST: &[Objective] = &[
    Objective {
        optional: true,
        prefer: &["reward", "thank", "accept", "celebrat"],
        needs: Some(&Done::Flag(LEADERS_DEAD)),
        ..plain(
            "be asked to the tieflings' feast",
            "WLD_Main_A",
            Goal::Talk(ZEVLOR),
            Done::Either(&Done::Either(&Done::Flag(INVITED), &Done::Flag(TIEFLINGS_GONE)), &Done::Liked(KARLACH, MORE_THAN_ANY)),
        )
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(INVITED)),
        undo: &[TIEFLINGS_GONE],
        ..plain("sleep for the night of the tieflings' feast", "WLD_Main_A", Goal::Nights, Done::Liked(KARLACH, MORE_THAN_ANY))
    },
];
/// More than anybody is ever thought of (a hundred at the most).
const MORE_THAN_ANY: i64 = 101;

/// Whether the step `o` is the night of the feast, had as it should be: she is courted, and the tieflings may go.
pub(in crate::play::story::walkthrough) fn feasted(player: &Player, o: &Objective) -> bool {
    o.undo.contains(&TIEFLINGS_GONE) && player.story.host().is_some_and(|host| player.bridge.flag(COURTING, host).unwrap_or(false))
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

/// Whether the step `o` is a night of the courtship of Karlach.
pub(in crate::play::story) fn her_night(o: &Objective) -> bool {
    [FEAST, FIRE, TOWN].into_iter().flatten().any(|night| night.name == o.name && night.goal == Goal::Nights)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the step of this name stands in the main line.
    fn at(name: &str) -> usize {
        MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"))
    }

    #[test]
    fn the_way_to_karlach_is_steps_of_the_line() {
        assert!(TO_HER.iter().all(|name| MAIN_LINE[at(name)].level == "WLD_Main_A"));
        assert!(at(TO_HER[0]) < at(TO_HER[1]), "the paladins fall before she is asked along");
        assert!(TO_HER[2..].iter().all(|name| MAIN_LINE[at(name)].optional), "the story does not wait for the iron");
    }

    #[test]
    fn the_way_to_the_feast_is_steps_of_the_line_and_no_roaming() {
        assert!(TO_THE_FEAST.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "in the line's order");
        for name in TO_THE_FEAST {
            let step = &MAIN_LINE[at(name)];
            assert!(step.level == "WLD_Main_A" && !matches!(step.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes), "{name}");
        }
        let night = &MAIN_LINE[at("sleep for the night of the tieflings' feast")];
        assert!(night.goal == Goal::Nights && night.undo == [TIEFLINGS_GONE], "missed, it is slept again from the save before");
        assert!(FEAST.iter().all(|o| o.optional), "the story of another lead does not wait for it");
    }

    #[test]
    fn the_iron_for_the_second_mending_is_fetched_though_the_first_is_done() {
        let iron = &MAIN_LINE[at(FOR_HER_HEART)];
        assert!(iron.level == "WLD_Main_A" && iron.optional && at(FOR_HER_HEART) < at("have Dammon finish Karlach's engine at Last Light"));
        let Done::Either(&Done::Held(held), &Done::Flag(second)) = iron.done else { panic!("done with iron in hand, or with no more use for it") };
        assert!(held.contains("InfernalMetal") && second.contains("KarlachSecondUpgrade"), "not with the first mending");
    }

    #[test]
    fn what_is_let_be_and_what_is_done_for_the_allies_are_side_matters_of_the_line() {
        for name in LITTLE.iter().chain(&FOR_ALLIES) {
            assert!(MAIN_LINE[at(name)].optional && MAIN_LINE[at(name)].level == "WLD_Main_A", "{name}");
        }
        assert!(!FOR_ALLIES.iter().any(|name| LITTLE.contains(name)));
    }

    #[test]
    fn on_the_road_through_the_cursed_lands_nobody_is_left_behind() {
        for name in STRAYS {
            assert!(strays(&MAIN_LINE[at(name)]), "{name}: a side matter of the cursed lands");
        }
        let kept = [
            "free Minthara from the mind's torturer",
            "walk Minthara out of Moonrise",
            "recruit Minthara",
            "open the gnomes' cell",
            "open the tieflings' cell",
            "take the Spear of Night",
            "save Rolan from the shadows on the battlefield",
        ];
        assert!(!kept.iter().any(|name| strays(&MAIN_LINE[at(name)])), "an ally's step is gone for");
        assert!(curse::LINE.iter().all(strays), "nor is the curse lifted");
        assert!(PAYS.iter().all(|name| strays(&MAIN_LINE[at(name)])), "what pays is let be once the level is had");
        assert!(at(PAYS[0]) < at("step into the pool to the Shadowfell"), "the experience is had before the first act's lands are closed");
    }

    #[test]
    fn moonrise_its_prison_and_the_colony_are_farmed_before_the_road_to_the_city() {
        for name in FARMED {
            let step = &MAIN_LINE[at(name)];
            assert!(matches!(step.goal, Goal::Hunt | Goal::Explore) && step.level == "SCL_Main_A", "{name}");
            assert!(at(name) < at("take the road to Baldur's Gate"), "{name}: before the lands are left");
        }
    }

    #[test]
    fn no_step_waits_for_the_roaming_that_is_left_out() {
        let left_out: Vec<&str> = MAIN_LINE
            .iter()
            .filter(|o| roams(o) || for_its_own_sake(o) || strays(o))
            .chain(LET_BE.into_iter().flatten())
            .chain(MAIN_LINE.iter().filter(|o| road::left(Lead::default(), o)))
            .map(|o| o.name)
            .chain(LITTLE)
            .collect();
        assert!(left_out.contains(&"explore the wild country") && left_out.contains(&"explore the shadow-cursed lands"));
        for o in MAIN_LINE {
            assert!(!matches!(o.needs, Some(Done::GivenUp(name)) if left_out.contains(name)), "{}: would never be come to", o.name);
        }
    }

    #[test]
    fn a_brain_destroyed_is_taken_back_for_whoever_has_the_gift_alone() {
        let (gifted, urge) = (Lead { urge: true, accepted: true, ..Lead::default() }, Lead { urge: true, ..Lead::default() });
        let (brain, orin) = (&MAIN_LINE[at("destroy the brain")], &MAIN_LINE[at("kill Orin")]);
        assert_eq!(gifted.lost_by(brain), [BRAIN_TOLD_TO_DIE]);
        assert!(gifted.lost_by(orin).is_empty() && urge.lost_by(brain).is_empty() && Lead::default().lost_by(brain).is_empty() && Lead::default().lost_by(orin).is_empty());
        for name in ["kill Orin", "take Orin's stone", "take the altar's key from Orin", "send Halsin home from Orin's altar"] {
            assert_eq!(urge.lost_by(&MAIN_LINE[at(name)]), [GIFT_MISSED, FATHER_REFUSED], "{name}");
        }
        assert_eq!(gifted.lost_by(&MAIN_LINE[at("see the docks through")]), [BRAIN_TOLD_TO_DIE], "on the docks too, where it is too late for anything else");
        assert!(BRAIN_TOLD_TO_DIE.as_bytes()[BRAIN_TOLD_TO_DIE.len() - 37] == b'_');
    }

    #[test]
    fn the_last_gates_ask_the_urge_for_a_level_less() {
        let (urge, other) = (Lead { urge: true, ..Lead::default() }, Lead::default());
        assert_eq!([5, 6, 8, 9, 10, 11, 12].map(|level| urge.asked(level)), [5, 6, 8, 9, 9, 10, 11]);
        assert_eq!([6, 10, 12].map(|level| other.asked(level)), [6, 10, 12]);
        assert_eq!([11, 12].map(|level| Lead { accepted: true, ..urge }.asked(level)), [10, 12], "the brain is gone to in full strength");
        assert!(urge.reach("CTY_Main_A", 10) == 11 && urge.reach("SCL_Main_A", 8) == 8 && other.reach("CTY_Main_A", 10) == 10);
    }

    #[test]
    fn karlach_is_mended_then_a_partner_then_taken_out_all_before_orin() {
        let order = [
            "enter the Last Light Inn",
            "have Dammon finish Karlach's engine before all else at Last Light",
            "sleep for Karlach's night by the fire",
            "ask Isobel for her blessing",
            "have Dammon finish Karlach's engine at Last Light",
            "take the road to Baldur's Gate",
            "take Karlach out to the town",
            "give Felogyr's the word",
            "rent the Elfsong's upper floor",
            "fight the githyanki behind the Elfsong's wine cask",
            "get past the death knight",
            "go to Orin in her temple",
        ];
        assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "in this order");
    }

    #[test]
    fn no_journey_back_to_the_first_act_is_made_for_what_was_gone_by() {
        for name in TRIPS_BACK {
            assert!(MAIN_LINE[at(name)].level == "SCL_Main_A" && matches!(MAIN_LINE[at(name)].goal, Goal::Travel(_)), "{name}");
            assert!(!MAIN_LINE.iter().any(|o| o.name != name && matches!(o.needs, Some(Done::GivenUp(of)) if of == &name)), "{name}: nothing waits for it");
        }
    }

    #[test]
    fn a_lead_who_does_not_court_her_sleeps_no_night_for_it() {
        assert!(!her_night(&FEAST[0]) && her_night(&FEAST[1]), "being asked is no night");
        for o in FIRE.iter().chain(TOWN) {
            assert!(her_night(o), "{}: waited for longer than another", o.name);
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
        for flag in [REALLY_DARK_URGE, FATHER_ACCEPTED, FATHER_REFUSED, BEATEN_BY_ORIN, GIFT_MISSED, COURTING, PARTNERS, WENT_OUT, INVITED, TIEFLINGS_GONE] {
            assert!(flag.len() > 37 && flag.as_bytes()[flag.len() - 37] == b'_', "{flag}");
        }
    }
}
