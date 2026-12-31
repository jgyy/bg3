//! The mind flayers' parasites still to be had in the third act, gathered for the party's illithid powers (where each lies:
//! bg3.wiki/wiki/Illithid_powers, checked against the game's scripts and the live game, 2026-12-16). The party picked up what lay in
//! its way and belonged to nobody; those on somebody's desk, behind an illusion or in a chest of somebody's it passed by.
//!
//! Not gathered: what only a murder brings (the two Flymms, slaves of their own son; the healer Darbonna and 'Deadeye' Mibbs, of the
//! Flaming Fist): none of them does the party harm, and the Fists jail whoever kills their own.
//!
//! And the Emperor's gift, the Astral-Touched Tadpole, shared with every companion who has a tadpole of their own (the user, 2026-12-20:
//! "all party member obtain illithid powers", "revert save such that every party member use it"): the host opens their mind to it on the
//! astral shore (`dialog::allies`), it stays in the pack, and each companion of the party is talked into it ([`RIVINGTON`],
//! [`CITY`]). One who agrees communes with it a moment later by the story's own doing, has the powers it brings, and with them a say in
//! the plain ones (`GLO_Tadpole_PostEA.txt`: "Astral acceptance is automatic regular acceptance"): `menus::tadpoles` shares those out.
//! Every word is the game's own, out of each companion's talk (read with `probes/dialog.py`).

use std::time::{Duration, Instant};

use serde_json::json;

use super::*;
use crate::logging::Logger;
use crate::play::Step;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The specimen on the desk in the Lodge's upper floor.
const LODGE: &str = "S_LOW_TheLodge_TadpoleJar_095cd8f1-4b14-4121-b672-94802ffd7c90";
/// The one on the alchemist's counter in Sorcerous Sundries.
const SUNDRIES: &str = "UNI_TadpolePowerJar_002_a27e968b-2214-48c9-a4c9-b7a2d58cdddc";
/// The one by the cauldron in the cellar of the Blushing Mermaid.
const MERMAID: &str = "UNI_TadpolePowerJar_000_e3e9cb2a-4618-44a6-aeae-489ea71c07bc";
/// The one on a table of the Steel Watch's laboratory, under its foundry.
const LABORATORY: &str = "S_LOW_LabRoomTadpole_1921681c-3d59-4384-96fd-396d1a55a2d5";
/// Set as the party steps into the hag's cellar under the Blushing Mermaid, a level-11 place behind its own quest (Act3b_LOW_BlushingMermaid.txt:
/// the party-progress trigger of the "haggy cellar"). The jar by the cauldron is not walked to before: with no way on towards it, the step came
/// back every minute and a half and dropped out again, 2026-12-21.
const MERMAID_CELLAR: Done = Done::Flag("LOW_BlushingMermaid_State_EnteredHagCellar_NoHagReveal_42a4b333-0d02-4397-b232-9d35aa1ccccd");
/// A wooden trunk on the ship by the foundry's docks: an illusion, gone as soon as a hand is laid on it.
const TRUNK: &str = "S_LOW_TadpoleTransport_SolidCrate01_9c036c50-d32e-4e32-8ccd-eaec2dac7620";
/// What it hides: Ketheric's shipment to Gortash, six specimens in a nursery that no blow may hit (all in it break with it).
const NURSERY: &str = "S_LOW_TadpoleTransport_Nursery_0dceaf04-93ff-41dd-8497-3dd833f30527";
/// The specimen on a barrel of the smugglers of Rivington's beach.
const SMUGGLERS: &str = "S_WYR_SmugglersCave_TadpolePowerJar_01_29ee35b4-01ea-4f34-b52a-de673903f5b1";
/// The store aboard their ship, with two more.
const SHIP_STORE: &str = "BLD_Ship_Xebec_A_Booth_000_b5383213-4fbd-4f91-aa73-387ad63f6676";
/// The chest by Gortash's bed on the top floor of Wyrm's Rock.
const GORTASH_CHEST: &str = "S_WYR_KillDirectorGortash_GortashsChest_5065d932-5680-4c2b-8a9b-b94c5f524f82";
/// Enver Gortash.
const GORTASH: &str = "S_GLO_Gortash_b878a854-f790-4999-95c4-3f20f00f65ac";

/// The object flag of one who has agreed to the Emperor's tadpole.
const EVOLVES: &str = "GLO_Daisy_State_AstralIndividualAccepted_9c5367df-18c8-4450-9156-b818b9b94975";
/// The status of one who has taken the gift in.
const HALF_ILLITHID: &str = crate::play::state::HALF_ILLITHID;
/// The story's flag of the gift handed to the party.
const RECEIVED: &str = "GLO_Tadpole_State_ReceivedAstralTadpole_390b8985-7256-42c0-a205-62e5f275d55d";
/// The gift itself, by its kind: whichever thing of the party's packs is one.
const ASTRAL: &str = "~LOOT_MF_Tadpole_Astral";
/// The same, as the story asks for it.
const GIFT: &str = "LOOT_MF_Tadpole_Astral_A_4a82e6f2-839f-434e-addf-b07dd1578194";
/// The gift is not there to be shared: never handed over, or in nobody's pack.
const NO_GIFT: Done = Done::Either(&Done::Unset(RECEIVED), &Done::Lacks(ASTRAL));
/// What is said to a companion for the gift, the opening first and then each one's own words (the rolls among them: a failed one ends the talk).
const EVOLVE: &[&str] = &[
    "astral-touched tadpole",
    "special tadpole",
    "discuss the tadpole",
    // (Astarion, of a host who has evolved: his mind is entered, and he is told it is to protect himself.)
    "enter his mind",
    "push into his fear",
    "become part-illithid. to protect yourself",
    // (Gale, by how well he thinks of the host.)
    "don't be coy",
    "truly unique power",
    "wield this power well",
    // (Karlach, the same; then the freedom she is after, not the threat.)
    "every advantage we can get",
    "consider it, karlach",
    "really think we should do this",
    "we'll be free",
    // (Wyll: the Coast he is sworn to, or what the host feels of it.)
    "emperor promises incredible powers",
    "sword coast's future is at stake",
    "connect with wyll",
    // (Lae'zel, Minsc, Minthara, Shadowheart.)
    "connect with lae",
    "you'll be unstoppable",
    "make all the difference",
    "become greater",
    "going to love what you can do",
    // (Minsc, who is offered the gift only once he has agreed to use the tadpole he has: the minds that mingled bring the talk about it, and in that one
    // his Dynaheir, whose face the Emperor wore to him. None of it was ever said, and he alone of the nine was left as he was, 2026-12-23.)
    "appeared as someone you lost",
    "make you relive her death",
    "i'm a good listener",
    "care to elaborate",
    "only reason we were able to save you",
    "we need its power",
    "with the emperor's help, we can control",
    "when our minds mingled",
    "walked between planes",
    "uncomfortable with our new power",
    "[persuasion]",
];
/// What is not said in those talks: what lets the matter drop for good, and what wounds.
const LET_BE: &[&str] = &[
    "sever the connection",
    "let's drop this",
    "drop the matter",
    "speak no more",
    "won't speak of it again",
    "don't need to use it",
    "don't have to use",
    "not yet",
    "wasn't going to ask",
    "won't try to change it",
    "feeble coward",
    "forgotten wretch",
    "you're nothing",
    "weakest moment",
    "worst bodyguard",
    "wary of all mind flayers",
    "too dumb to be breathing",
    "then let's talk about something else",
];

/// The global flag set once the gift has been destroyed (stomped on, crushed): nobody can have it, and the save before it is the way back.
const DESTROYED: &str = "GLO_Tadpole_Event_AstralTouchedTadpoleDestroyed_7c43d181-2bb0-ed4d-5fed-c19752617955";

/// Declares when a companion is done with the Emperor's gift: agreed to it and took it in, or the gift is not there to be shared. (Not "given up in an
/// earlier land": a talk that opened no conversation, as the three at the astral shore did on 2026-12-21, is no refusal, and a
/// companion left without the gift for it was never asked again, the user's wish of that day: "get every single party member to be half illithid".)
macro_rules! shared {
    ($done:ident, $who:ident, $nick:literal) => {
        #[doc = concat!("When ", $nick, " is done with the Emperor's gift.")]
        const $done: Done = Done::Either(&Done::Both(&Done::On(EVOLVES, $who), &Done::Status(HALF_ILLITHID, $who)), &NO_GIFT);
    };
}
shared!(ASTARION_DONE, ASTARION, "Astarion");
shared!(GALE_DONE, GALE, "Gale");
shared!(KARLACH_DONE, KARLACH, "Karlach");
shared!(LAEZEL_DONE, LAEZEL, "Lae'zel");
shared!(WYLL_DONE, WYLL, "Wyll");
shared!(SHADOWHEART_DONE, SHADOWHEART, "Shadowheart");
shared!(MINSC_DONE, MINSC, "Minsc");
shared!(MINTHARA_DONE, MINTHARA, "Minthara");

/// Minsc has come round to the tadpole he carries: the gift is not to be spoken of with him before.
const MINSC_ROUND: Done = Done::Either(&Done::On(AGREES, MINSC), &MINSC_DONE);
/// The object flag of one who has agreed to use the tadpole they carry.
const AGREES: &str = "GLO_Daisy_State_IndividualAccepted_8d442938-2051-4b53-8e4c-4dccb08f35f8";
/// Set as the first specimen opens the powers to the party.
const POWERS_OPEN: &str = "GLO_Tadpole_State_TreeUnlocked_f7691d3d-345b-4984-8eed-6f238a9f84be";
/// What is said to a companion for the powers of the tadpole they carry: the opening, then the easiest of each one's rolls.
const JOIN_IN: &[&str] = &[
    // (Shadowheart.)
    "what do you make of them",
    "the odds are stacked against us",
    // (Lae'zel, her second roll the easier for the queen she serves.)
    "making use of the tadpole's power",
    "we should also avail ourselves",
    "you are no good to",
    "living example",
    // (Wyll.)
    "illithid potential the dream visitor",
    "just look at me, how potent",
    "shouldn't we seize every possible advantage",
    // (Karlach, who asks after it herself once the host has used one, and is asked later on by the first of these: without it the host took leave of her seven times over, 2026-12-27.)
    "about our tadpole powers",
    "these tadpoles could give us powers",
    "next tadpole we find is yours",
    "i was hoping you might",
    "can't you see by my example",
    "you deserve power like this",
    "there's a lot to be gained here",
    "we need all the help we can get",
    // (What each of them hangs on, for the party to be ready for the first roll: see `dialog::checks::expected`.)
    "[persuasion]",
];
/// What is not said there: what lets the matter drop.
const NOT_NOW: &[&str] = &[
    "i'll have to think about it",
    "maybe later",
    "don't expect you to do anything you don't want",
    "not at all",
    "change subjects",
    "move on to other matters",
    "perhaps you're right",
    "excessive caution",
];

/// The step that brings the companion `$who` round to the tadpole they carry, once the powers are open and while they walk with the host: each specimen found is shared out from
/// then on, one power to each page a round. (Gale and Astarion need no asking, nobody carries one of Halsin and Jaheira. "Make full use of all available tadpole", the user, 2026-12-24:
/// Karlach had them all to herself, seven powers, and the three beside her none.)
macro_rules! joins {
    ($name:literal, $who:ident) => {
        Objective {
            optional: true,
            guided: true,
            rethrown: true,
            prefer: JOIN_IN,
            avoid: NOT_NOW,
            needs: Some(&Done::Both(&Done::Flag(POWERS_OPEN), &Done::InParty($who))),
            ..plain($name, "WLD_Main_A", Goal::Talk($who), Done::On(AGREES, $who))
        }
    };
}

/// The step that shares the gift with the companion `$who` (`$nick` in the log) in the land `$level`, named by `$place`: they
/// are fetched from camp by the roster if they are not of the party ([`Objective::with`]).
macro_rules! member {
    ($level:expr, $place:literal, $nick:literal, $who:ident, $done:ident) => {
        gift(concat!("share the Emperor's gift with ", $nick, $place), $level, $who, $done, &[$who])
    };
}

/// The steps that share the gift with the companions in the land `$level`, named by `$place`, in the order of the party's usual wishes.
/// (Halsin and Jaheira carry no tadpole.) Each companion is fetched from camp where they are not of the party, so that every
/// one of them is asked in the land where the party is, whoever walks with the host.
macro_rules! sharing {
    ($level:expr, $place:literal) => {
        &[
            member!($level, $place, "Karlach", KARLACH, KARLACH_DONE),
            member!($level, $place, "Astarion", ASTARION, ASTARION_DONE),
            member!($level, $place, "Gale", GALE, GALE_DONE),
            member!($level, $place, "Shadowheart", SHADOWHEART, SHADOWHEART_DONE),
            member!($level, $place, "Lae'zel", LAEZEL, LAEZEL_DONE),
            // (Never asked at all until the user missed him among them: "get all party members to be half illithid", 2026-12-26.)
            member!($level, $place, "Wyll", WYLL, WYLL_DONE),
            member!($level, $place, "Minthara", MINTHARA, MINTHARA_DONE),
            Objective { needs: Some(&MINSC_ROUND), ..member!($level, $place, "Minsc", MINSC, MINSC_DONE) },
        ]
    };
}

/// The step that talks the companion `who` into the Emperor's gift: a talk that turns on a roll (a lost one is had again, the user's wish), with the cleric's guidance on it; `with` is who is fetched
/// from camp for it.
const fn gift(name: &'static str, level: &'static str, who: &'static str, done: Done, with: &'static [&'static str]) -> Objective {
    Objective { optional: true, guided: true, rethrown: true, undo: &[DESTROYED], prefer: EVOLVE, avoid: LET_BE, with, ..plain(name, level, Goal::Talk(who), done) }
}

/// The gift shared with every companion, fetched from camp where need be, at Rivington and Wyrm's Crossing. (Not on the astral shore, where it is come by: the game lets no companion talk
/// there, and each was asked twice for nothing, 2026-12-25.)
pub const RIVINGTON: &[Objective] = sharing!("BGO_Main_A", " at Rivington");
/// Before Minsc's own: a talk of its own, with no roll in it, which ends as he agrees to use the tadpole he has. (As one with the gift's, its end was taken for a
/// roll lost, and he was made to forget it by a save loaded, again and again, 2026-12-23.)
pub const ROUND: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&Done::Flag(super::quests::MINSC_JOINED)),
    prefer: EVOLVE,
    avoid: LET_BE,
    with: &[MINSC],
    ..plain("bring Minsc round to the tadpole he carries", "CTY_Main_A", Goal::Talk(MINSC), MINSC_ROUND)
}];
/// And in the Lower City, for whoever was still not asked, or not won over.
pub const CITY: &[Objective] = sharing!("CTY_Main_A", " in the city");

/// The three parasites of the smugglers on Rivington's beach, taken as soon as the party is there: the first long rest after the beach's fight
/// begins takes them out of the ship's booth and off the barrel (`PROC_WYR_Smugglers_ClearCave`, `Act3_WYR_SmugglersCave.txt`; the research of
/// 2026-12-21), so they come before the rest of the third act, whose rests would lose them.
pub const BEACH: &[Objective] = &[jar("take the smugglers' parasite at Rivington's beach", "BGO_Main_A", SMUGGLERS), jars("take the parasites aboard the smugglers' ship", "BGO_Main_A", SHIP_STORE)];

// --- What the earlier steps left lying (the audit of 2026-12-18 and the user's wish of 2026-12-21, "help code all of it out"): bodies that
// hold a parasite only once they are searched, and jars nobody passed by. Each step is of its own land: the line takes up only those of the
// land the party stands in, so one of the first act is taken on a journey back for experience, as the others are.

/// The parasite on a shelf of the Emerald Grove's druid library (a story item: nothing picks it up in passing).
const LIBRARY_JAR: &str = "UNI_TadpolePowerJar_000_828c2d73-e7e9-404b-a10a-f637a2243091";
/// Edowin, the priest of the conquering god, who falls outside the owlbear cave.
const EDOWIN: &str = "S_FOR_PriestConqueringGod_003_21507c79-dfea-421a-b149-4b5646d3941d";
/// The flind of the gnolls' cave on the Risen Road.
const FLIND: &str = "S_PLA_ConflictedFlind_Boss_34464430-fed8-4f50-86d5-bd35846920a0";
/// The goblins' chiefs who carry one: their priestess, and the hobgoblin of their throne. (The third, Minthara, is of the party's camp in the end.)
const GUT: &str = "S_GOB_GoblinPriest_b983c336-9a14-4e9b-adb9-4689e7e0afa9";
/// The other.
const RAGZLIN: &str = "S_GOB_GoblinKing_11337af0-6a57-426b-a820-c4b00923dd54";
/// Nere, the drow of Grymforge who has to be stood against for the gnomes.
const NERE: &str = "S_UND_TheDrowNere_06bf05c5-216b-4eaf-91f5-8f1dd3d57f30";
/// Marcus, the Flaming Fist's spy at Last Light.
const MARCUS: &str = "S_HAV_FlamingSpy_acb1dd9e-952b-4281-8e30-ec6f671493a6";
/// The two guards of Moonrise's front steps.
const MALIK: &str = "S_MOO_EntranceGuard_001_b302d246-59ff-48ee-8247-0e3bcfd4b38e";
/// The other.
const MERIM: &str = "S_MOO_EntranceGuard_002_2ab30cea-d3f1-4aa4-8c83-b8b700ef0048";
/// Z'rell, the executioner of Moonrise's hall.
const ZRELL: &str = "S_MOO_Executioner_8e75eb3b-7551-485e-8f98-2bf2e51d3e84";
/// Linsella, the gnoll master of Moonrise's kitchen.
const LINSELLA: &str = "S_MOO_Kitchen_GnollMaster_627dfc1c-56e1-4e56-9920-56e381e72c53";
/// Krizt, the patroller of Moonrise's docks.
const KRIZT: &str = "S_MOO_DockPatroller_002_e7e5e250-5f80-4424-9c25-287d79142a1b";
/// The Zhentarim's vat on Moonrise's docks, with two parasites in it that no hand opens: they are had as it is taken up, or broken.
const DOCK_VAT: &str = "S_MOO_DockVat_000_f503073f-8373-483e-8955-f8b05a627a4f";
/// The colony's brine pool in the tadpoling centre, whose depths give up a parasite to one who looks well (a check of Perception, once for each).
const BRINE_POOL: &str = "S_COL_BrinePool_Interact_68ba6c98-9e45-4521-b2ab-19b75fe03d69";
/// What the pool gives up.
const BRINE_JAR: &str = "S_COL_TadpolingCentre_TadpolePowerJar_dac897b8-1c53-49c5-aef3-b6017fe75fd5";
/// Set once the pool is empty.
const BRINE_EMPTY: &str = "COL_TadpolingCentre_State_BrinePoolEmpty_af7d6534-ab6e-46eb-9de6-ecf5235993cd";
/// The parasite in the sixth vault of the Counting House.
const VAULT_JAR: &str = "S_LOW_CountingHouse_Vault6_TadpolePowerJar_109299f7-b47d-450d-91bb-e73bec3e59fe";
/// The great door before the Counting House's high security vaults.
const GREAT_DOOR: &str = "S_LOW_CountingHouse_GreatDoor_97933ead-8014-4241-8d83-477e658d9b44";
/// Its code, 1356: the year in the head banker's book, which the sign before the plates tells one to look for (bg3.wiki/wiki/The_Counting_House). Nine plates lie in three rows of
/// three, the first by the door; the way leads between them, and only over the four.
pub(crate) const GREAT_DOOR_CODE: super::Code = super::Code {
    sign: "S_LOW_CountingHouse_PinCodeSign_783b51d3-9d6d-46e7-887d-af48abfa713f",
    before: [-958.25, 41.75, 782.75],
    first: &[
        [-949.25, 40.75, 783.4],
        [-945.45, 40.75, 783.4],
        [-943.64, 40.75, 785.28],
        [-945.45, 40.75, 783.4],
        [-945.45, 40.75, 779.6],
        [-943.68, 40.75, 777.7],
        [-945.45, 40.75, 779.6],
        [-947.25, 40.75, 781.49],
        [-947.25, 40.75, 777.66],
    ],
    again: &[
        [-945.45, 40.75, 779.6],
        [-947.25, 40.75, 777.66],
        [-945.45, 40.75, 779.6],
        [-945.45, 40.75, 783.4],
        [-943.64, 40.75, 785.28],
        [-945.45, 40.75, 783.4],
        [-945.45, 40.75, 779.6],
        [-943.68, 40.75, 777.7],
        [-945.45, 40.75, 779.6],
        [-947.25, 40.75, 781.49],
        [-947.25, 40.75, 777.66],
    ],
};
/// The one in the laboratory under Crimson Draughts.
const DRAUGHTS_JAR: &str = "UNI_TadpolePowerJar_b5692f60-e101-443d-8420-c47c9de93b7f";
/// The one in Omeluum's room aboard the Iron Throne.
const IRON_JAR: &str = "S_IRN_OmeluumRoom_TadpoleJar_99df584a-fec1-443b-b2da-273304ab9c30";
/// Avery Sonshal, the fireworks house's keeper.
const AVERY: &str = "S_LOW_FireworksHouse_AverySonshal_21359690-36ec-43d3-bfed-98c24f523fc7";
/// Churg Elvek, who stirs up the docks.
const CHURG: &str = "S_LOW_VoloFate_Agitator_e896b270-21cd-4d5c-8b99-be87929f77f0";
/// Edenosa Cracklewall of Bloomridge Park.
const EDENOSA: &str = "S_LOW_Park_Edenosa_Cracklewall_980f2182-100a-4c30-9965-5bbae804a511";

/// The step that searches the body of `$body` for the parasite it holds, once it lies dead: a dead character struck at is opened as a
/// click on it does, and its parasite taken first into the host's own pack ([`crate::play::story::loot::window`]); the step is done once
/// that window was worked through (a body that had been searched in passing is shut at once). (The story puts the parasite in a True Soul's
/// pack only on the request to loot it, so a body unlooted looked empty: `Done::Emptied` would have been done at the start.)
macro_rules! search {
    ($name:literal, $level:literal, $body:ident) => {
        Objective { optional: true, needs: Some(&Done::Dead($body)), ..plain($name, $level, Goal::Attack($body), Done::GivenUp($name)) }
    };
}

/// The step that takes the parasite `$jar` where it lies (as [`jar`] does, but written out for a macro's const context), once `$needs` is
/// done where there is one: a jar in a vault or under boards cannot be reached before.
///
/// One in the party's hands is taken: before the dream's visitor has spoken it is carried, and used up only then. (Undone until it was used up, the
/// library's was given up on in every area the party set foot in: it "stood" there, in the host's own pack. Five seconds each time, 2026-12-23.)
macro_rules! found {
    ($name:literal, $level:literal, $jar:ident) => {
        Objective { done: Done::Either(&Done::Destroyed($jar), &Done::Held($jar)), ..jar($name, $level, $jar) }
    };
    ($name:literal, $level:literal, $jar:ident, $needs:expr) => {
        Objective { needs: Some($needs), done: Done::Either(&Done::Destroyed($jar), &Done::Held($jar)), ..jar($name, $level, $jar) }
    };
}

/// The first act's: the companions brought round to their own, the library's jar, and the bodies of Edowin, the flind, the goblins' chiefs and Nere. (The
/// three jars of the githyanki infirmary are the crèche's own line's: asked for here as well, from the trail outside, they were given up at once, 2026-12-25.)
pub const ACT1: &[Objective] = &[
    joins!("bring Shadowheart round to the tadpole she carries", SHADOWHEART),
    joins!("bring Lae'zel round to the tadpole she carries", LAEZEL),
    joins!("bring Wyll round to the tadpole he carries", WYLL),
    joins!("bring Karlach round to the tadpole she carries", KARLACH),
    found!("take the parasite from the druids' library", "WLD_Main_A", LIBRARY_JAR),
    search!("search Edowin's body for a parasite", "WLD_Main_A", EDOWIN),
    search!("search the flind's body for a parasite", "WLD_Main_A", FLIND),
    search!("search the goblins' priestess for a parasite", "WLD_Main_A", GUT),
    search!("search the goblins' war chief for a parasite", "WLD_Main_A", RAGZLIN),
    search!("search Nere's body for a parasite", "WLD_Main_A", NERE),
];

/// The second act's: the bodies of Marcus, Moonrise's guards, its executioner, the kitchen's gnoll master and the docks' patroller, the
/// Zhentarim's vat, and the colony's brine pool with what it gives up.
pub const ACT2: &[Objective] = &[
    search!("search Marcus's body for a parasite", "SCL_Main_A", MARCUS),
    search!("search Malik's body for a parasite", "SCL_Main_A", MALIK),
    search!("search Merim's body for a parasite", "SCL_Main_A", MERIM),
    search!("search Z'rell's body for a parasite", "SCL_Main_A", ZRELL),
    search!("search Linsella's body for a parasite", "SCL_Main_A", LINSELLA),
    search!("search Krizt's body for a parasite", "SCL_Main_A", KRIZT),
    // (Broken in the sight of the dock guards it turns them hostile: carried off, as the line's other crates are. Its two parasites are whoever's takes it up, at once: Shadowheart had two
    // to spend and the vat was empty, yet the step, done only by the breaking, came up at every land's edge and stood three seconds each time, 2026-12-25.)
    // (Not before Minthara is out of the towers: the way to the docks leads past their guards, and a theft seen there is a fight that takes her, 2026-12-23.)
    found!("take the Zhentarim's vat from Moonrise's docks", "SCL_Main_A", DOCK_VAT, &act2::DROW_SETTLED),
    Objective {
        optional: true,
        needs: Some(&Done::There(BRINE_JAR)),
        ..plain("look into the colony's brine pool", "SCL_Main_A", Goal::Use(BRINE_POOL), Done::Either(&Done::Flag(BRINE_EMPTY), &Done::Destroyed(BRINE_JAR)))
    },
];

/// The mind flayer newly changed in the loft of Rivington's windmill (Act3_WYR_Windmill.txt).
const NEWBORN: &str = "S_WYR_Windmill_MF_2084666f-59fb-470f-bb68-4523cf881d17";
/// Its brain, found on it: eaten, it is one parasite more to spend, unless the creature was fed first.
const NEWBORN_BRAIN: &str = "S_WYR_Windmill_MF_Brain_09c288c0-bcba-45d5-bdfe-bbbc01a3dbc8";
/// Set as its brain is eaten.
const BRAIN_EATEN: &str = "WYR_Windmill_State_AteMindflayerBrain_cc9adfb3-9456-4ad1-b11c-d5f461fe779f";
/// Set as it is fed a body: it gives the same for that, once ("and as you have aided me, so I shall aid you").
const NEWBORN_FED: &str = "WYR_Windmill_State_BodyGiven_500f48b2-6888-7f02-b3de-7c17f051dd8d";

/// Rivington's windmill: the mind flayer asleep in its loft, weak and hungry, kills the people of the picnic below for whoever tells it to feed itself, and
/// gives a parasite for a corpse brought. Struck down it gives the same, by its brain, and nobody is eaten.
pub const WINDMILL: &[Objective] = &[
    Objective {
        optional: true,
        rested: true,
        prefer: &["attack"],
        ..plain("strike down the newborn mind flayer in Rivington's windmill", "BGO_Main_A", Goal::Attack(NEWBORN), Done::Either(&Done::Dead(NEWBORN), &Done::Flag(NEWBORN_FED)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Dead(NEWBORN)),
        ..plain(
            "take the newborn mind flayer's brain",
            "BGO_Main_A",
            Goal::Take(NEWBORN_BRAIN),
            Done::Either(&Done::Held(NEWBORN_BRAIN), &Done::Either(&Done::Flag(BRAIN_EATEN), &Done::Flag(NEWBORN_FED))),
        )
    },
    Objective {
        optional: true,
        needs: Some(&Done::Held(NEWBORN_BRAIN)),
        ..plain("eat the newborn mind flayer's brain for its power", "BGO_Main_A", Goal::Use(NEWBORN_BRAIN), Done::Either(&Done::Flag(BRAIN_EATEN), &Done::Flag(NEWBORN_FED)))
    },
];

/// A body was looted in passing: the step that would search it is done, and nobody walks back to it.
pub(crate) fn searched(player: &mut crate::play::Player, body: &str) {
    let steps = ACT1.iter().chain(ACT2).chain(LINE);
    let done = steps.filter(|o| matches!((o.goal, o.done), (Goal::Attack(whose), Done::GivenUp(_)) if crate::bridge::osi::same(whose, body)));
    for o in done.map(|o| o.name).collect::<Vec<_>>() {
        crate::log_info!(LOG, "{o}: its body was looted already");
        player.story.give_up_for_nothing(o);
    }
}

/// The Iron Throne's: the parasite in Omeluum's room, before the captives are let out (the climb back up is the timed one).
pub const IRON: &[Objective] = &[found!("take the parasite from Omeluum's room aboard the Iron Throne", "IRN_Main_A", IRON_JAR)];

/// The step that takes up the specimen `jar` where it lies.
const fn jar(name: &'static str, level: &'static str, jar: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, ..plain(name, level, Goal::Take(jar), Done::Destroyed(jar)) }
}

/// The step that takes the specimens out of `holder`.
const fn jars(name: &'static str, level: &'static str, holder: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, ..plain(name, level, Goal::Specimens(holder), Done::Emptied(holder)) }
}

/// The parasites of the third act, gathered before the Lower City is gone through, its shops too: every fight after it has their powers.
/// (Behind the shops and a dozen errands, the six of the foundry's ship were walked away from at 25 m, 2026-12-22.)
pub const LINE: &[Objective] = &[
    // Act3b_LOW_Boosters.txt: a trunk is used, never struck (the blow goes through it into the nursery). Its two Steel Watchers fell
    // in the fight for Volo on these docks.
    Objective { optional: true, ..plain("see through the trunks on the foundry's ship", "CTY_Main_A", Goal::Use(TRUNK), Done::Either(&Done::There(NURSERY), &Done::Emptied(NURSERY))) },
    Objective { needs: Some(&Done::There(NURSERY)), ..jars("take the parasites of the foundry's shipment", "CTY_Main_A", NURSERY) },
    jar("take the parasite from the Lodge", "CTY_Main_A", LODGE),
    jar("take the parasite from Sorcerous Sundries", "CTY_Main_A", SUNDRIES),
    found!("take the parasite from the Mermaid's cellar", "CTY_Main_A", MERMAID, &MERMAID_CELLAR),
    Objective { needs: Some(&super::allies::foundry::KEEPER_DEAD), ..jar("take the parasite from the Steel Watch's laboratory", "CTY_Main_A", LABORATORY) },
    // (His rooms are guarded ground while he lives: with him dead nobody is left to mind.)
    Objective { needs: Some(&Done::Dead(GORTASH)), ..jars("take the parasite out of Gortash's chest", "BGO_Main_A", GORTASH_CHEST) },
    // (The Counting House's sixth vault, behind the great door whose lock no thieves' tools open: its code is trodden, by the host alone, the others standing off the plates.
    // The blood merchant's laboratory, with its boards broken.)
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&Done::Flag(super::act3::BANK_VAULTS)),
        ..plain("tread the code of the Counting House's great door", "CTY_Main_A", Goal::Tread(&GREAT_DOOR_CODE), Done::Opened(GREAT_DOOR))
    },
    // (Each vault has a lock of 30: Astarion's hand is the one for it, and the tools are for this one first.)
    Objective { with: &[super::ASTARION], sleepless: true, ..found!("have Astarion pick the Counting House's sixth vault for its parasite", "CTY_Main_A", VAULT_JAR, &Done::Opened(GREAT_DOOR)) },
    found!("take the parasite from the laboratory under Crimson Draughts", "CTY_Main_A", DRAUGHTS_JAR, &super::act3::DRAUGHTS_OPEN),
    search!("search Avery's body for a parasite", "CTY_Main_A", AVERY),
    search!("search Churg Elvek's body for a parasite", "CTY_Main_A", CHURG),
    search!("search Edenosa's body for a parasite", "CTY_Main_A", EDENOSA),
];

/// How long after one agreed to the Emperor's gift nobody is spoken to, for his call to come.
const CALL_COMES: Duration = Duration::from_secs(10);

/// Whether one of `team` has just agreed to the Emperor's gift and his call is still to come: a conversation begun in that moment cuts it off for good. (Minthara was won in
/// camp for the second time, and asked two seconds later whether she would come along, 2026-12-25.) He calls nobody who is not of the party: in two runs she agreed in camp, was waited for ten
/// seconds for nothing, joined and took the tadpole out of the pack ([`missed`]), 2026-12-31.
pub(crate) fn call_awaited(player: &mut crate::play::Player, who: &str) -> Result<bool, crate::bridge::BridgeError> {
    if !player.bridge.flag(EVOLVES, who)? || player.bridge.has_status(who, HALF_ILLITHID)? {
        return Ok(false);
    }
    let now = Instant::now();
    let called = if player.bridge.in_party(who)? { now } else { now.checked_sub(CALL_COMES).unwrap_or(now) };
    let since = *player.story.roster_of.agreed.entry(crate::bridge::osi::guid(who).to_string()).or_insert(called);
    Ok(since.elapsed() < CALL_COMES)
}

/// How long after one used the gift the Emperor is given to answer.
const ANSWERS: Duration = Duration::from_secs(8);
/// How often one uses the gift before they are left as they are.
const USES: u8 = 4;

/// Has `who` take the Emperor's gift in who agreed to it (the step `o`) and was never called: the story calls the Emperor a moment after the agreement and does not call twice, so a
/// conversation begun in that moment (Gale's, as the party was put together again) left Minthara agreed and unchanged (2026-12-21). A player has the companion consume the tadpole
/// out of the pack then, and is answered (`TemplateUseStarted` in `GLO_Tadpole_PostEA.txt`, which asks for the agreement and no more); so does the bot. The step; None where
/// there is nothing to make up for.
pub(crate) fn missed(player: &mut crate::play::Player, o: &Objective, who: &str) -> Result<Option<Step>, crate::bridge::BridgeError> {
    if o.prefer != EVOLVE || !player.bridge.flag(EVOLVES, who)? || player.bridge.has_status(who, HALF_ILLITHID)? || call_awaited(player, who)? {
        return Ok(None);
    }
    let key = crate::bridge::osi::guid(who).to_string();
    let (uses, last) = player.story.roster_of.consumed.get(&key).copied().unzip();
    if last.is_some_and(|at: Instant| at.elapsed() < ANSWERS) {
        return Ok(Some(Step::Waited("the Emperor's answer".into())));
    }
    let gift =
        player.bridge.query("GetItemByTemplateInPartyInventory", &[json!(GIFT), json!(who), serde_json::Value::Null])?.and_then(|a| a.get(2)?.as_str().map(str::to_string)).filter(|i| !i.is_empty());
    let Some(gift) = gift.filter(|_| uses.unwrap_or(0) < USES) else {
        crate::log_info!(LOG, "{}: {who} agreed and the Emperor's call never came: left as they are", o.name);
        player.story.give_up_for_nothing(o.name);
        return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
    };
    if player.bridge.item_in_inventory(GIFT, who)?.is_none() {
        player.bridge.call("ToInventory", &[json!(gift), json!(who), json!(1), json!(0), json!(0)])?;
        return Ok(Some(Step::Acted("handed over the Emperor's gift".into())));
    }
    crate::log_info!(LOG, "{}: {who} agreed and was never called: takes the tadpole out of the pack", o.name);
    player.story.roster_of.consumed.insert(key, (uses.unwrap_or(0) + 1, Instant::now()));
    player.bridge.use_item(who, &gift, "bg3bot_gift")?;
    Ok(Some(Step::Acted("took the Emperor's gift in".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_companion_is_done_with_the_gift_once_it_is_taken_in_and_not_only_agreed_to() {
        for done in [ASTARION_DONE, GALE_DONE, KARLACH_DONE, LAEZEL_DONE, SHADOWHEART_DONE, WYLL_DONE, MINSC_DONE, MINTHARA_DONE] {
            assert!(
                matches!(done, Done::Either(Done::Both(Done::On(EVOLVES, a), Done::Status(HALF_ILLITHID, b)), _) if a == b),
                "agreement alone left Minthara unchanged when the Emperor's call met another talk: {done:?}"
            );
        }
    }

    #[test]
    fn a_body_is_searched_only_once_it_is_dead_and_a_jar_taken_only_once_it_is_seen() {
        let mut searches = 0;
        for o in ACT1.iter().chain(ACT2).chain(IRON).chain(LINE) {
            match (o.goal, o.needs) {
                (Goal::Attack(body), Some(Done::Dead(dead))) => {
                    assert_eq!(*dead, body, "{}: the body it waits for is the body it searches", o.name);
                    assert_eq!(o.done, Done::GivenUp(o.name), "{}: done once the body's window was worked through", o.name);
                    searches += 1;
                }
                (Goal::Attack(_), _) => panic!("{}: a body is never struck at while it lives", o.name),
                _ => {}
            }
        }
        assert!(searches >= 10, "the bodies of Edowin, the flind, the goblins' two chiefs, Nere, Marcus, Moonrise's five, Avery, Churg Elvek and Edenosa");
    }

    #[test]
    fn every_step_of_the_gift_is_a_guided_talk() {
        for o in RIVINGTON.iter().chain(CITY) {
            assert!(o.guided && o.undo == [DESTROYED] && o.prefer == EVOLVE, "{}", o.name);
        }
    }
}
