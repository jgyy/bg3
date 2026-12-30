//! The goblin camp's stretch of the first act (Act1_GOB_*.txt): Volo and the pain priest while the camp is at peace, then its three
//! leaders, the druid Halsin, and the way down under the temple.

use super::super::progress::open;
use super::*;
use crate::bridge::BridgeError;
use crate::play::Player;

/// The goblin camp's leaders: the priestess Gut, the war chief Dror Ragzlin, the drow Minthara.
pub(super) const GOBLIN_LEADERS: [&str; 3] =
    ["S_GOB_GoblinPriest_b983c336-9a14-4e9b-adb9-4689e7e0afa9", "S_GOB_GoblinKing_11337af0-6a57-426b-a820-c4b00923dd54", "S_GOB_DrowCommander_25721313-0c15-4935-8176-9f134385451b"];
/// The door of the goblins' temple in their camp's yard, and the door inside that leads back out.
pub(in crate::play::story::walkthrough) const TEMPLE_DOORS: (&str, &str) =
    ("S_GOB_ThroneRoom_Door_Entrance_bf8a7b29-383d-4344-bbe6-b72f10c1ba50", "S_GOB_ThroneRoom_Door_Exit_7cfeb44e-e17e-44ea-b42e-b2a4a4fca58c");
/// How far from its inner door the temple reaches (its halls lie a land away from the camp on the level's map).
const TEMPLE_WIDE: f64 = 250.0;
/// Volo's guard in the goblin camp's sanctum, the cage door, and the flags of his freeing.
const VOLO_GUARD: &str = "S_GOB_VoloGuard_c25f0e79-b9f7-453c-8138-964bca267d93";
/// Volo himself, who recites on the stage of the goblins' yard until he is heard out, then sits in his cage in the sanctum.
const VOLO: &str = "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa";
/// Set once Volo was led off the stage to his cage.
pub(in crate::play::story::walkthrough) const VOLO_CAGED: &str = "GOB_VoloBallad_State_InCage_a48a226c-9789-4d13-2771-0daa94f112b7";
/// Set while Volo recites on the yard's stage: he is brought there once the party first walks into the camp
/// (Act1_GOB_VoloBallad.txt:49-94); before, he is at the grove, with a talk of his own.
const VOLO_ON_STAGE: &str = "GOB_VoloBallad_State_OnStage_0bc1d7d7-9129-4c6e-188d-054640cea3b9";
/// Set once the goblins of the yard have turned on the party.
const YARD_HOSTILE: &str = "GOB_FestivitiesArea_State_Hostile_d5ee4e10-d88b-4226-9607-41b7399a837f";
/// Abdirak, the priest of Loviatar in the goblins' sanctum (Act1_GOB_PainPriest.txt).
const PAIN_PRIEST: &str = "S_GOB_PainPriest_cad1854b-8f41-4038-b640-156ee0272f81";
/// Set while he has somebody to strike (the talk agreed to), and once the strokes are over, whatever came of them.
const PENANCE: (&str, &str) = ("GOB_PainPriest_State_HasPenitent_dc689f8e-9728-569e-32fa-8698d254dd6d", "GOB_PainPriest_State_PostPlayerPenance_103d9832-d8e2-415d-bde0-6e2d1599c636");
/// The spot by the sanctum's wall where his strokes fall: whoever is to be struck stands in it, the chest bare, facing the wall; and
/// a candlestick on a wall forty metres on, straight through that wall from the spot (nothing nearer lies that way).
const PENANCE_BOX: (&str, &str) = ("S_GOB_PenanceBox_c7f47012-d006-4cb7-9af3-5d4d0f2b9ca7", "LTS_DUN_Candlestick_Wall_A_030_8772afb3-d2d6-4dfd-9afb-5bda345b9945");
/// Set by a stroke answered the wrong way (a cry held back, a roll lost): his goddess's blessing is not given then.
const PENANCE_SPOILT: &str = "GOB_PainPriest_Event_BadReaction_7bd8c1e4-c23c-4115-9f99-8e7fd16a626c";
/// The penance is over, or not to be had any more.
const PENANCE_OVER: Done = Done::Either(&Done::Flag(PENANCE.1), &Done::Flag(LEADERS_DEAD));
/// The door of Volo's cage.
const VOLO_CAGE: &str = "S_GOB_VoloBallad_CageDoor_e370ae71-e10a-4a6c-9635-94783ae772cd";
/// Set once the guard gave Volo over to the party.
pub(in crate::play::story::walkthrough) const VOLO_GIVEN: &str = "GOB_VoloBallad_State_GuardGaveVoloToPlayers_e1041faa-5c24-bb66-92e9-4826f46d7e90";
/// Set once Volo is out of his cage.
pub(in crate::play::story::walkthrough) const VOLO_ESCAPED: &str = "GOB_VoloBallad_State_VoloEscaped_13ae819f-b0b7-434d-9ebb-cee412b1a407";
/// The moon disks of the defiled temple's puzzle (Act1_GOB_TempleAccess.txt): two rows of two.
const MOON_DISKS: [&str; 4] = [
    "S_GOB_TempleAccess_Disk11_a8bd8016-7cc5-4a5a-92de-15613aebc266",
    "S_GOB_TempleAccess_Disk12_75ae740b-0cf0-411f-b49d-9d339711493c",
    "S_GOB_TempleAccess_Disk21_242d119d-cb79-45d4-a394-b190f488fa22",
    "S_GOB_TempleAccess_Disk22_fca07efd-bd0c-4936-9e9d-2df2532864f7",
];
/// The shortest turning of them that opens the door, from how they stand untouched (worked out from the script's rules).
const MOON_TURNS: &[&str] = &[MOON_DISKS[0], MOON_DISKS[0], MOON_DISKS[1], MOON_DISKS[2], MOON_DISKS[3], MOON_DISKS[3], MOON_DISKS[1]];
/// The hidden lever beside the disks (a sconce on the wall, Act1_GOB_TempleAccess.txt `SHA_TempleAccess_Lever`): pulled, it opens the
/// door however the disks stand. Locked once a disk is turned, its lock picked (bg3.wiki, Destructoid: DC 15).
const MOON_SCONCE: &str = "S_GOB_TempleAccess_SconceHolder_c9efc370-7ed3-4c2e-a9b3-f2b5fc159b70";
/// Set once the disks stand right and the door opens: the way down to the Underdark.
pub(in crate::play::story::walkthrough) const MOONS_SET: &str = "GOB_TempleAccess_Event_PuzzleSolved_e48a7760-a5b2-4f2e-9e9c-52645d772bd3";
/// Whether he has left the goblin camp, and whether he is back at the grove.
const HALSIN_LEAVES: &str = "GOB_WolfPens_Event_HalsinLeavesGoblinCamp_a247e755-d8a0-4938-d122-d8ad9f48a674";
/// Whether he is back at the grove.
const HALSIN_BACK: &str = "GLO_Halsin_State_Returned_5af86099-47f9-ba69-199a-fe91292a41bd";
/// The step in at the temple's door, behind which the goblins' leaders are fought.
const INTO_THE_TEMPLE: &str = "enter the goblins' temple";

/// What lapses with the goblins' leaders dead and can be done yet, where `o` is the step into their temple: gone to before it, wherever it lies, with leave for its journey by the map. (The temple
/// lay 266 m off and the swamp 670, and Kagha was never unmasked, with a fight and a quest's points to be had for it, 2026-12-30.)
pub(super) fn before_the_temple(player: &mut Player, host: &str, o: &Objective) -> Result<Option<&'static Objective>, BridgeError> {
    if o.name != INTO_THE_TEMPLE || !player.story.lead.quests {
        return Ok(None);
    }
    for step in UNMASKING.iter().filter_map(|name| MAIN_LINE.iter().find(|m| m.name == *name)) {
        if !player.story.given_up.contains_key(step.name) && open(player, host, step.level, step)? {
            player.story.waypoints.owed.press(step.name);
            return Ok(Some(step));
        }
    }
    Ok(None)
}

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // The goblin camp (Act1_GOB_*.txt): its three leaders are what the first act is about, and the experience the
    // lands beyond are meant to be entered with (a party that walked past them stood at their gates three levels
    // short). The camp lets a marked one walk in; each leader is struck where it stands, the priestess first (she
    // has the fewest about her), after a night's rest and with the game saved at the door. With all three dead the
    // druid Halsin, whom they hold, is free.
    // Volo, whom the goblins hold (Act1_GOB_VoloBallad.txt; bg3.wiki/wiki/Rescue_Volo), before the leaders fall. On the yard's
    // stage first: while he recites there his guard has one line and the cage is not to be opened (both objectives came to nothing
    // twice, 2026-12-18). He is heard out and praised, and is led to his cage in the sanctum.
    // (Only while he is on the stage: sought at the grove before the party had been to the camp, his talk there, questions about the
    // goblins and the dragon, was had twice and the objective given up, 2026-12-18.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(VOLO_ON_STAGE)),
        prefer: &["rapt attention", "bravo"],
        avoid: &["leave", "attack"],
        ..plain(
            "hear Volo out on the goblins' stage",
            "WLD_Main_A",
            Goal::Talk(VOLO),
            Done::Either(&Done::Either(&Done::Flag(VOLO_CAGED), &Done::Flag(YARD_HOSTILE)), &Done::Either(&Done::Flag(VOLO_GIVEN), &Done::Flag(VOLO_ESCAPED))),
        )
    },
    // (Their temple is another place on the level's map: its door in the camp's yard leads there, and the door
    // inside leads back.)
    grow!("grow to level 4 for the goblin camp", "WLD_Main_A", 4),
    // (The grove's smith, its halfling and the hag at her stall once more, with Karlach along and the wild country's gold: all but the
    // halfling are gone from there once the goblins' leaders are dead and the tieflings take the road.)
    Objective {
        optional: true,
        ..plain(
            "buy from the grove's traders before the goblin camp",
            "WLD_Main_A",
            Goal::Shop(shops::GROVE_AGAIN),
            Done::Either(&Done::GivenUp("buy from the grove's traders before the goblin camp"), &Done::Flag(LEADERS_DEAD)),
        )
    },
    super::captive::FREED[0],
    super::captive::FREED[1],
    super::captive::FREED[2],
    super::captive::FREED[3],
    super::captive::FREED[4],
    super::captive::FREED[5],
    // (Grat sells in the yard only while the camp is at peace: scrolls to raise the dead, potions, food.)
    Objective {
        optional: true,
        ..plain("buy from the goblin camp's trader", "WLD_Main_A", Goal::Shop(shops::GOBLIN_YARD), Done::Either(&Done::GivenUp("buy from the goblin camp's trader"), &Done::Flag(LEADERS_DEAD)))
    },
    Objective {
        needs: Some(&grown!("grow to level 4 for the goblin camp", 4)),
        ..plain(INTO_THE_TEMPLE, "WLD_Main_A", Goal::Use(TEMPLE_DOORS.0), Done::Either(&Done::Near(TEMPLE_DOORS.1, TEMPLE_WIDE), &Done::Flag(LEADERS_DEAD)))
    },
    super::captive::SPOKEN_FOR[0],
    super::captive::SPOKEN_FOR[1],
    super::captive::HEALER,
    // (His guard is talked round by a lie, never by the blow nor by the 250 gold she names; on the stage's own talk, or by the cage.
    // Unlocking it without her word is a crime.)
    Objective {
        optional: true,
        prefer: &["plans for this", "one of my own", "taken a shine", "he looks weak"],
        avoid: &["leave", "modest sum", "as little", "read her thoughts", "set him free", "attack", "kill", "lord's ransom"],
        ..plain("talk Volo's guard into giving him up", "WLD_Main_A", Goal::Talk(VOLO_GUARD), Done::Either(&Done::Unset(VOLO_CAGED), &Done::Either(&Done::Flag(VOLO_GIVEN), &Done::Flag(VOLO_ESCAPED))))
    },
    // (Given up, he is walked to his cage and its door is unlocked and swings open of itself; he sits in it until he is spoken
    // to, then drinks his potion, and is in the camp once the party has left the temple or slept (`PROC_GOB_VoloBallad_Escape`).
    // The open door was taken for the end of it, and he sat there while the leaders fell, 2026-12-18. He is waited for at the
    // cage: his talk there is his only once he has been walked in.)
    Objective {
        optional: true,
        ..plain("go to Volo's cage", "WLD_Main_A", Goal::Reach(VOLO_CAGE, 4.0), Done::Either(&Done::Unset(VOLO_GIVEN), &Done::Either(&Done::Flag(VOLO_CAGED), &Done::Flag(VOLO_ESCAPED))))
    },
    Objective {
        optional: true,
        prefer: &["camp", "get out of here", "go", "free"],
        avoid: &["attack", "stay"],
        ..plain(
            "see Volo out of his cage",
            "WLD_Main_A",
            Goal::Talk(VOLO),
            Done::Either(&Done::Either(&Done::Unset(VOLO_GIVEN), &Done::Unset(VOLO_CAGED)), &Done::Either(&Done::Flag(VOLO_ESCAPED), &Done::Step("DEN_VoloAdventure", "VoloEscaped"))),
        )
    },
    // Loviatar's Love (bg3.wiki/wiki/Loviatar's_Love: a bonus to blows and wisdom throws while hurt, for good): Abdirak's penance,
    // while the sanctum is at peace. He is agreed with first (GOB_PainPriest: "And how would you do that?", "All right, why not?",
    // his own scourge); then the one to be struck stands by the wall he points at ("Simply face that wall - and stay absolutely
    // still"), the chest bare (`QRY_GOB_PainPriest_IsBareChest`) and the face to the wall, within fifty degrees of it (his own
    // script, Scripts/anubis/node/Act1/Goblin/GOB_PainPriest.ann: stood there a minute facing another way, he did not lift his
    // hand, 2026-12-18): the one who stands there is turned to it. Each of the three strokes (GOB_PainPriest_Penance) is answered
    // by asking for more: Wyll's threats are his best roll by far (10, 10 and 5 to beat; the cries are a performance). A cry
    // held back or a roll lost spoils it, and is taken back.
    // (Asked to talk again instead of standing there, he said the same twice and the talk was given up as come to nothing.)
    Objective {
        optional: true,
        prefer: &["and how would you do that", "all right, why not", "curious", "what you're having", "why are you so interested", "what's a follower", "why are you beating yourself", "clever man"],
        avoid: &["touch me", "don't need any", "no interest", "possessive", "changed my mind", "none of your concern", "appalling", "leave", "dagger", "handaxe"],
        ..plain("agree to the pain priest's penance", "WLD_Main_A", Goal::Talk(PAIN_PRIEST), Done::Either(&Done::Flag(PENANCE.0), &PENANCE_OVER))
    },
    Objective {
        optional: true,
        bare: true,
        stays: true,
        braves: true,
        guided: true,
        unsaved: true,
        prefer: &["child can hit harder", "you look tired", "hit me as hard as you can", "yelp loudly", "writhe in exaggerated agony", "ah, mercy", "enjoyed myself"],
        avoid: &["hold back", "deep breath", "grit your teeth", "slow your", "that's enough", "changed my mind", "leave"],
        undo: &[PENANCE_SPOILT],
        ..plain("stand bare before the pain priest's strokes", "WLD_Main_A", Goal::Stand(PENANCE_BOX.0, PENANCE_BOX.1), Done::Either(&Done::Unset(PENANCE.0), &PENANCE_OVER))
    },
    // (Roah Moonglow runs for good at the first blow struck in the temple: what she sells is bought before it.)
    Objective {
        optional: true,
        ..plain("buy from the goblins' quartermaster", "WLD_Main_A", Goal::Shop(shops::SANCTUM), Done::Either(&Done::GivenUp("buy from the goblins' quartermaster"), &Done::Flag(LEADERS_DEAD)))
    },
    Objective {
        focus: &[GOBLIN_LEADERS[0]],
        rested: true,
        ..plain("strike down the goblins' priestess", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[0]), Done::Either(&Done::Dead(GOBLIN_LEADERS[0]), &Done::Flag(LEADERS_DEAD)))
    },
    // (The drow, Minthara, is knocked out, not killed: Minthara joins the party at Moonrise if they live.)
    Objective {
        focus: &[GOBLIN_LEADERS[2]],
        knock_out: &[GOBLIN_LEADERS[2]],
        rested: true,
        ..plain(
            "strike down the drow who leads the goblins",
            "WLD_Main_A",
            Goal::Attack(GOBLIN_LEADERS[2]),
            Done::Either(&Done::Dead(GOBLIN_LEADERS[2]), &Done::Either(&Done::Status("KNOCKED_OUT", GOBLIN_LEADERS[2]), &Done::Flag(LEADERS_DEAD))),
        )
    },
    // (With all three dead the tieflings ask the party to their feast, on the next night in camp, and Karlach asks for the night there of a host she thinks well of, 20 at
    // least: the achievement "Hot Date" begins with it and with nothing else. Short of that she is talked with before the last of them falls, about what she is owed. Done at
    // once for any lead but the Dark Urge.)
    Objective {
        optional: true,
        with: &[KARLACH],
        needs: Some(&Done::Both(&Done::Dead(GOBLIN_LEADERS[0]), &Done::Either(&Done::Dead(GOBLIN_LEADERS[2]), &Done::Status("KNOCKED_OUT", GOBLIN_LEADERS[2])))),
        ..plain("win Karlach over before the last of the goblins' leaders falls", "WLD_Main_A", Goal::Talk(KARLACH), Done::Either(&Done::Liked(KARLACH, 20), &Done::Flag(LEADERS_DEAD)))
    },
    // (The war chief last: with him down the checkpoint's guards, the backup, the worg pens and the scrying eyes turn on
    // the party (Act1_GOB_BattleStations.txt), and the drow is better struck with them still looking on.)
    Objective {
        focus: &[GOBLIN_LEADERS[1]],
        rested: true,
        ..plain("strike down the goblins' war chief", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[1]), Done::Either(&Done::Dead(GOBLIN_LEADERS[1]), &Done::Flag(LEADERS_DEAD)))
    },
    // (Halsin, in the worg pens beyond (Act1_GOB_WolfPens.txt), in a bear's shape the goblins torment: the bear is
    // taken up for, never struck. A companion from the second act on, once back at the grove from here.)
    Objective {
        prefer: &["side with the freed bear", "attack the goblins", "stop it", "he's helpless", "help", "free", "grove", "yes"],
        avoid: &["attack the bear", "throw a rock at the bear", "aim for his eye", "leave the bear"],
        ..plain("free the druid Halsin", "WLD_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::Flag(HALSIN_LEAVES), &Done::Flag(HALSIN_BACK)))
    },
    // (Before the temple is left: the door behind the moon disks leads down to the Underdark, a land of its own to explore.)
    Objective { optional: true, ..plain("open the way under the goblins' temple", "WLD_Main_A", Goal::UseEach(MOON_TURNS), Done::Flag(MOONS_SET)) },
    // (The turns are right only from disks untouched: a restart between two of them began them again on disks half turned, a load
    // after a few left them turned on, and the way down stayed shut, the Underdark's four areas never stood in, 2026-12-18.)
    Objective { optional: true, ..plain("pull the hidden lever beside the moon disks", "WLD_Main_A", Goal::Use(MOON_SCONCE), Done::Flag(MOONS_SET)) },
    Objective { passage: true, ..plain("leave the goblins' temple", "WLD_Main_A", Goal::Use(TEMPLE_DOORS.1), Done::Far(TEMPLE_DOORS.1, TEMPLE_WIDE)) },
];
