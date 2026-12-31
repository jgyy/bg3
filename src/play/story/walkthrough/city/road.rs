//! The Dark Urge's road through the third act: from Rivington to the night at the town, to Orin and the father's gift, to the brain, and past all else.
//!
//! What the act holds for the levels is done only until they are had ([`TENTH`] before the bridge, [`ELEVENTH`] in the city), and what brings no experience at all ([`TRIFLES`],
//! [`LET_BE`]) is not done: "character is wasting time walking around help focus on hot date achievements" (the user, 2026-12-23), "there are 3 steam achievements to obtain, be
//! extremely focused on that" (2026-12-24).
//!
//! Gortash is met by a pact ([`PACT_LINE`]) and not killed. His death takes the Iron Throne and the Steel Watch's foundry first, three of the longest and hardest parts of the city, and
//! none of it is asked for by an achievement of this campaign: with Orin dead and the father's gift taken he gives his word and waits at the pool
//! (Act3_WYR_KillDirectorGortash.txt; the pool's door then asks for no stone of his, `QRY_END_EmperorPreludeCave_CanTraverseToMorphicPool`).

use super::super::act3::{self, ALERT, OFFICE_DOOR, TO_WYRMS_ROCK};
use super::super::allies::{self, cellars, florrick, foundry, gale, hope};
use super::super::{plain, quests, tadpoles, waypoints, Done, Goal, Objective};
use super::urge::{Lead, FATHER_ACCEPTED};
use super::{rivington, valeria, wyrmway, TRIP};

/// The level the party goes over the bridge at: until it is had, all that Rivington and Wyrm's Crossing pay for is done.
const TENTH: i64 = 10;
/// The level Bhaal's temple asks of this campaign's party ([`super::urge::Lead::asked`]): until it is had, all that the Lower City pays for is done.
const ELEVENTH: i64 = 11;
/// The level the brain asks for: with the father's gift taken, what the Lower City still pays for is done until this one is had ("why not farm a bit more exp?", the user, 2026-12-24).
const TWELFTH: i64 = 12;

/// The stretches of the line that lead to none of what this campaign is for: the parasites and the gifts shared, the waypoints, the companions' own ends, the wyrm, the House of Hope, the
/// Throne, the foundry and Gortash's fall. (Counsellor Florrick is let be with them: her execution is put off until somebody has heard of it, so not gone to she lives.)
const LET_BE: [&[Objective]; 23] = [
    tadpoles::RIVINGTON,
    tadpoles::BEACH,
    tadpoles::ROUND,
    tadpoles::CITY,
    tadpoles::LINE,
    tadpoles::IRON,
    quests::HIGH_HARPER,
    quests::BUSKING,
    quests::HEART,
    quests::PALE_ELF,
    waypoints::CITY,
    act3::THRONE,
    allies::DUKE,
    allies::TOWER,
    florrick::LINE,
    foundry::LINE,
    wyrmway::LINE,
    wyrmway::CHOICE,
    cellars::LINE,
    hope::LINE,
    gale::LINE,
    valeria::LINE,
    act3::GORTASH_FALL,
];

/// The steps of the other stretches that pay nothing: shops, errands for a clown, an ox and a postmaster, a vault with its guards about it.
const TRIFLES: [&str; 55] = [
    // (A tour of the whole town: what the brain asks for is bought in one go before it. "Help focus more on the 2 steam achievements", the user, 2026-12-24.)
    "buy from the Lower City's shops",
    "rent the Elfsong's upper floor",
    "camp on the Elfsong's upper floor",
    "walk every corner of the astral plane's shore",
    "buy from Rivington's traders",
    "buy from Wyrm's Crossing's traders",
    "agree to carry the strange ox into the city",
    "pick up the apple the strange ox turned into",
    "hear the Gur's leader out",
    "buy from the circus's traders",
    "tell the ringmaster of her clown",
    "take on the search for the postmaster's letters",
    "have Tara leave the posthouse's pigeons be",
    "take the first of the missing letters",
    "take the second of the missing letters",
    "hand the postmaster his letters",
    "buy from Wyrm's Rock's quartermaster",
    "take Dribbles' torso from under the Open Hand",
    "dig behind the circus's stage",
    "take the rat's note out of the chest",
    "read the rat's note",
    "talk Popper out of Dribbles' hand",
    "bring the ringmaster all of her clown",
    "eat the newborn's brain for a tadpole point",
    "find the waypoint Rivington",
    "find the waypoint South Span of Wyrm's Crossing",
    "win a pass to the Counting House's vaults",
    "show the pass at the Counting House's stairs",
    "show the pass before the Counting House's vaults",
    "open the gates of the Counting House's checkpoint",
    "beat the guards of the Counting House's vaults",
    "tell the Elfsong's cook that his rats are dead",
    "take the forsaken skull from the sewers",
    "set the forsaken skull on its skeleton",
    "look about the hall of the Emperor's hideout",
    "take Balduran's old sword from the Emperor's hideout",
    "buy from Nocturne in the cloister",
    "step into Ramazith's Tower",
    "leave Ramazith's Tower",
    "speak for Minsc to the Emperor",
    "break the wall of Boo's cell",
    "ask Minsc along",
    "stand by the Guild against the Zhentarim",
    "hear Nine-Fingers' thanks",
    "take the parasite out of Gortash's chest",
    "break the boards of Crimson Draughts",
    "break the other boards of Crimson Draughts",
    "meet the gremlin in the Baldur's Mouth's press",
    "take the piece that praises the party off the press's shelf",
    "load the press with the piece that praises the party",
    "hear the head banker out on his stolen gold",
    "take the bank's stolen gold",
    "bring the head banker his gold",
    "open Carrion's gilded chest",
    "take the Torch of Revocation from Carrion's chest",
];

/// What is done though the level is had, for all that the story does not wait on it: the way over the two bridges, the nights in the city, the captive on Orin's altar; and the hunts that
/// are the levels' own gates, which end with the level. And the Emperor's gift for the three who walk with the Dark Urge: "can help make all party members partial illithid" (the user,
/// 2026-12-24; Shadowheart alone was left). Those in camp are not fetched for it: they fight in no battle of this campaign.
const ROAD: [&str; 13] = [
    "share the Emperor's gift with Karlach in the city",
    "share the Emperor's gift with Shadowheart in the city",
    "share the Emperor's gift with Lae'zel in the city",
    "take the coronation pass from the bath in Sharess' Caress",
    "grow to level 10 for the Lower City",
    "go on into the Lower City with Jaheira",
    "camp in the Lower City's alley",
    "take Karlach out to the town",
    "grow to level 11 for the Murder Tribunal",
    "grow to level 12 for Bhaal's temple",
    "send Halsin home from Orin's altar",
    "grow strong enough for the brain",
    "strike down what is left on the astral plane's shore",
];

/// What is said at Gortash's coronation (WYR_KillDirectorGortash_Ceremony_*, and the talk with Karlach before it): his alliance is taken, and Karlach told to bide her time.
pub(in crate::play::story::walkthrough) const CIVIL: &[&str] = &[
    "accept",
    "alliance",
    "agree",
    "together",
    "think about it",
    "opportune moment",
    "shall be allies",
    "keep quiet",
    "dream of missing it",
    "keep things peaceful",
    "let us be gods",
    "strike at orin",
];
/// What sets the whole hall on the party there, or turns him down. (Two of them stand first for Karlach's partner and for the Dark Urge, and were said four times in three minutes, the
/// alarm raised and the save loaded each time, 2026-12-24.)
pub(in crate::play::story::walkthrough) const ALARMING: &[&str] = &[
    "attack",
    "never",
    "die",
    "kill",
    "prepare for battle",
    "stop this",
    "ending this here",
    "lead the charge",
    "time you paid",
    "to object",
    "taking you out",
    "dead man",
    "end this evil",
    "won't share",
    "on your own",
    "not siding",
    "not interested in bargaining",
    "reckoning awaits",
    "take your head",
    "you are next",
    "this sham of",
    "hells with your pact",
    "from a piece of metal",
];

/// The wizard Lorroakan met and struck down at Dame Aylin's side, five enemies in one room: gone for while the party that has the father's gift is short of the brain's level.
const WIZARD: [&str; 4] = ["step into Ramazith's Tower", "tell Dame Aylin of Lorroakan", "go up to Lorroakan at Dame Aylin's side", "strike Lorroakan down in his tower"];
/// The ways back out of his tower, which are taken whatever the level: it may be had up there.
const OUT_OF_THE_TOWER: [&str; 2] = ["leave Ramazith's Tower", "leave the fallen wizard's tower"];
/// The cloister under the House of Grief: two dozen at once, who cut the party down twice at the eleventh level (2026-12-21). Not gone to by a party that has the father's gift, whom
/// nothing of it brings nearer the end.
const CLOISTER: [&str; 5] = [
    "ask leave at the House of Grief",
    "sit down in the Mapping Room",
    "go down into the Cloister of Sombre Embrace",
    "fight Viconia for Shadowheart",
    "free Shadowheart's parents from the Chamber of Loss",
];

/// The Upper City's sewers, stood in for nothing but having stood in them: on this road no slot goes on their bars, for no rest follows before the brain. (Two of the fifth
/// circle were thrown at them on the way to it, 2026-12-24.)
const SEWERS: [&str; 2] = ["break the rusted bars of the sewers", "go down into the Upper City's sewers"];

/// Whether the party of the Dark Urge `lead` goes by the third act's step `o`, at the level it has (its least member's).
pub(super) fn left(lead: Lead, o: &Objective) -> bool {
    let enough = match o.level {
        "BGO_Main_A" => TENTH,
        "CTY_Main_A" if lead.accepted => TWELFTH,
        "CTY_Main_A" => ELEVENTH,
        "INT_Main_A" | "IRN_Main_A" => i64::MAX,
        "END_Main" => return lead.urge && SEWERS.contains(&o.name),
        _ => return false,
    };
    if ROAD.contains(&o.name) || lead.accepted && OUT_OF_THE_TOWER.contains(&o.name) {
        return false;
    }
    if lead.accepted && WIZARD.contains(&o.name) {
        return lead.level >= enough;
    }
    if lead.accepted && CLOISTER.contains(&o.name) {
        return true;
    }
    let of = |line: &&[Objective]| line.iter().any(|m| m.name == o.name);
    LET_BE.iter().any(of)
        || [rivington::CITY, TRIP].iter().any(of)
        || TRIFLES.contains(&o.name)
        || lead.level >= enough && (o.optional || o.goal == Goal::Hunt) && !PACT_LINE.iter().any(|m| m.name == o.name)
}

/// Set once Gortash has agreed to meet at the pool.
const PACT: &str = "WYR_KillDirectorGortash_State_AgreedToMeetInUndercity_1375d542-cf0a-49fd-927b-5c6bbce13ce4";
/// Set once the Morphic Pool is open to the party.
const POOL_OPEN: &str = "END_MorphicPool_State_UnlockedAccess_b65fedb8-ed89-4ccf-b20f-3338474bda18";
/// Ketheric's netherstone.
const KETHERIC_STONE: &str = "S_COL_CrownController_Ketheric_06b8891b-e71c-423b-8482-2680c3c16a4d";
/// Orin's.
const ORIN_STONE: &str = "S_LOW_CrownController_Orin_360b0dfd-8e0b-48d2-a079-fcf68c104d6b";
/// The pact is made, or the pool is open without it; or the lead has no father's gift, and Gortash falls instead ([`act3::GORTASH_FALL`]).
const AGREED: Done = Done::Either(&Done::Either(&Done::Flag(PACT), &Done::Flag(POOL_OPEN)), &Done::Unset(FATHER_ACCEPTED));

/// The pact with Gortash, for whoever has taken Bhaal's gift, the two stones in hand: his greeting with a pact in it is for one who carries both.
pub(in crate::play::story::walkthrough) const PACT_LINE: &[Objective] = &[
    plain("go back to Wyrm's Rock for the pact", "CTY_Main_A", Goal::Use(TO_WYRMS_ROCK), Done::Either(&Done::LeftLevel("CTY_Main_A"), &AGREED)),
    plain("carry Ketheric's netherstone to Gortash", "BGO_Main_A", Goal::Take(KETHERIC_STONE), Done::Either(&Done::Held(KETHERIC_STONE), &AGREED)),
    plain("carry Orin's netherstone to Gortash", "BGO_Main_A", Goal::Take(ORIN_STONE), Done::Either(&Done::Held(ORIN_STONE), &AGREED)),
    plain("go up to Gortash's office for the pact", "BGO_Main_A", Goal::Use(OFFICE_DOOR), Done::Either(&Done::Opened(OFFICE_DOOR), &AGREED)),
    // (WYR_KillDirectorGortash_GortashInOffice: he asks for the stones. "Take the Netherstones" is the end of the party, and so is the third answer; "the stones should be split between
    // us", then "Ketheric and Orin's stones stay with me", is the pact: "I was merely testing you." Karlach, where she is by, is told to be easy. He is spoken to: he greets whom
    // he sees, but Karlach's own scene with him came first, and he said nothing more to a party that stood in the room, 2026-12-24.)
    Objective {
        prefer: &["stay with me", "split between us", "easy, karlach", "too hasty", "that's why i killed orin", "we have bhaal's blessing", "morphic pool", "together", "agreed"],
        avoid: &["take the netherstones", "kill you", "all i want", "benefit from", "attack", "say goodbye", "heard all we need", "betray", "die", "destroy", "this ends now"],
        undo: &[ALERT],
        ..plain("make a pact with Gortash", "BGO_Main_A", Goal::Talk(act3::GORTASH), AGREED)
    },
];

#[cfg(test)]
mod tests {
    use super::super::super::MAIN_LINE;
    use super::*;

    /// The step of this name in the main line.
    fn step(name: &str) -> &'static Objective {
        MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"))
    }

    /// The Dark Urge at the head of a party of this level, the father's gift not taken yet.
    fn of(level: i64) -> Lead {
        Lead { urge: true, level, ..Lead::default() }
    }

    /// Where it stands.
    fn at(name: &str) -> usize {
        MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"))
    }

    #[test]
    fn every_step_named_is_one_of_the_third_act() {
        for name in TRIFLES.iter().chain(&ROAD).chain(&WIZARD).chain(&OUT_OF_THE_TOWER).chain(&CLOISTER) {
            assert!(["INT_Main_A", "BGO_Main_A", "CTY_Main_A"].contains(&step(name).level), "{name}");
        }
        assert!(!TRIFLES.iter().any(|name| ROAD.contains(name)));
        for name in ROAD {
            assert!(!left(of(0), step(name)) && !left(of(ELEVENTH), step(name)), "{name}: done at every level");
        }
    }

    #[test]
    fn what_the_campaign_is_for_is_never_gone_by() {
        for name in [
            "sleep in the intermezzo's camp",
            "rest, then take the road to Rivington",
            "see Gortash crowned",
            "go on into the Lower City",
            "take Karlach out to the town",
            "stop Dolor at the Facemaker's Boutique",
            "kill Sarevok at the Murder Tribunal",
            "open Bhaal's temple with the amulet",
            "go to Orin in her temple",
            "kill Orin",
            "take Orin's stone",
            "go back to Wyrm's Rock for the pact",
            "make a pact with Gortash",
            "return to the Lower City for the brain",
            "take the boat to the Morphic Pool",
        ] {
            assert!(!left(of(ELEVENTH), step(name)), "{name}");
        }
    }

    #[test]
    fn the_gift_is_shared_with_those_who_walk_with_the_urge_alone() {
        for (nick, shared) in [("Karlach", true), ("Shadowheart", true), ("Lae'zel", true), ("Astarion", false), ("Gale", false), ("Minthara", false), ("Minsc", false)] {
            let gift = step(&format!("share the Emperor's gift with {nick} in the city"));
            assert!([TENTH - 1, ELEVENTH].iter().all(|&level| left(of(level), gift) != shared), "{nick}");
        }
    }

    #[test]
    fn no_slot_goes_on_the_sewers_bars_before_the_brain() {
        let urge = Lead { accepted: true, trials: true, ..of(TWELFTH) };
        for name in SEWERS {
            let o = MAIN_LINE.iter().find(|o| o.name == name).expect("the step");
            assert!(left(urge, o) && !left(Lead::default(), o), "{name}");
        }
        assert!(MAIN_LINE.iter().filter(|o| o.level == "END_Main" && !SEWERS.contains(&o.name)).all(|o| !left(urge, o)), "nothing else of the end is gone by");
    }

    #[test]
    fn the_wizard_is_struck_down_for_the_brain_s_level_and_the_cloister_let_be() {
        let gifted = |level| Lead { accepted: true, ..of(level) };
        for name in WIZARD {
            assert!(!left(gifted(ELEVENTH), step(name)) && left(gifted(TWELFTH), step(name)) && left(of(ELEVENTH - 1), step(name)), "{name}");
        }
        assert!(OUT_OF_THE_TOWER.iter().all(|name| !left(gifted(TWELFTH), step(name))), "nobody is left up there");
        assert!(CLOISTER.iter().all(|name| left(gifted(ELEVENTH), step(name))));
    }

    #[test]
    fn what_pays_is_done_until_the_level_is_had() {
        for (name, level) in [("unmask the false Harpers in Danthelon's cellar", TENTH), ("hear what Nina Dortmell is at in the graveyard", ELEVENTH), ("fight Viconia for Shadowheart", ELEVENTH)] {
            assert!(!left(of(level - 1), step(name)) && left(of(level), step(name)), "{name}");
        }
        let gifted = |level| Lead { accepted: true, ..of(level) };
        let (graveyard, danthelon) = (step("hear what Nina Dortmell is at in the graveyard"), step("unmask the false Harpers in Danthelon's cellar"));
        assert!(
            !left(gifted(ELEVENTH), graveyard) && left(gifted(TWELFTH), graveyard) && left(gifted(ELEVENTH), danthelon),
            "the city pays on for the brain's level; nobody goes back over the bridge"
        );
        let (tour, once) = (step("buy from the Lower City's shops"), step("stock up for the brain"));
        assert!(left(of(ELEVENTH - 1), tour) && left(of(ELEVENTH), tour) && !left(of(ELEVENTH), once), "no tour of the shops: the party stocks up once, for the brain");
        assert!(left(of(1), step("free the Foundry's workroom")) && left(of(1), step("kill Gortash in his office")), "the pact is made instead");
    }

    #[test]
    fn no_step_of_the_story_is_left_out_but_the_shops_and_what_the_pact_stands_for() {
        let instead = [act3::THRONE, foundry::LINE, act3::GORTASH_FALL];
        for o in MAIN_LINE.iter().filter(|o| !o.optional && left(of(ELEVENTH), o)) {
            let known = matches!(o.goal, Goal::Shop(_) | Goal::Prizes | Goal::Hunt | Goal::Explore) || instead.iter().any(|line| line.iter().any(|m| m.name == o.name));
            assert!(known, "{}: the story waits for it", o.name);
        }
    }

    #[test]
    fn the_pact_is_made_after_orin_and_before_the_boat_by_the_urge_alone() {
        let order =
            ["kill Orin", "take Orin's stone", "go back to Wyrm's Rock for the pact", "make a pact with Gortash", "return to the Lower City for the brain", "take the boat to the Morphic Pool"];
        assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])));
        assert!(matches!(AGREED, Done::Either(_, &Done::Unset(FATHER_ACCEPTED))), "no other lead makes it");
        for flag in [PACT, ALERT, POOL_OPEN, FATHER_ACCEPTED] {
            assert!(flag.as_bytes()[flag.len() - 37] == b'_', "{flag}");
        }
    }

    #[test]
    fn nobody_is_struck_at_the_coronation() {
        use crate::play::dialog::{choose, Answer};
        let crowned = step("see Gortash crowned");
        let said = |texts: &[&str]| choose(&texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect::<Vec<_>>(), crowned.prefer, crowned.avoid);
        // (To Karlach, by her partner; then to him, by the Dark Urge.)
        let bide = "1. I couldn't stand to see Gortash get his hands on you again. Let's wait for a more opportune moment.";
        assert_eq!(said(&["2. Let's get him while we have the chance. Lead the charge.", bide]), Some(1));
        assert_eq!(
            said(&["2. Lead the charge, Karlach - Gortash dies <i>today</i>.", "1. I couldn't stand to see the Steel Watch get their hands on you. Let's wait for a more opportune moment."]),
            Some(1)
        );
        assert_eq!(
            said(&["4. Enough talk. It's time you paid for what you did to Karlach.", "1. Wait... you know <i>me</i> as well as Karlach?", "2. Don't talk to me. Talk to <i>her</i>."]),
            Some(1)
        );
        assert_eq!(said(&["1. Point taken. I'll keep things peaceful.", "2. <i>Prepare for battle.</i>", "3. I'm not taking orders from a piece of metal."]), Some(0));
        assert_eq!(said(&["1. <i>Prepare to object.</i>", "2. <i>Keep quiet.</i>"]), Some(1));
        assert_eq!(said(&["1. The brain, the crown, it will all be mine. And I <i>won't share</i>.", "2. You're on your own, Gortash.", "3. I'll think about it. No promises."]), Some(2));
        assert_eq!(said(&["1. How about I take your head instead?", "2. Fine. Let's get this sham coronation over with.", "3. Let the ceremony begin. I wouldn't dream of missing it."]), Some(2));
    }
}
