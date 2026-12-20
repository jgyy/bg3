//! Between the second and third acts: the intermezzo's camp (`INT_Main_A`), where the githyanki fall on the party as
//! it sleeps, the astral plane the portal takes it to, and the road on to Rivington.
//!
//! The whole of it plays in and from a camp, so its objectives are pursued there too (see [`INTERLUDE`]): the camp's
//! own night, rest and leaving are the upkeep's; the objective tells the fight that wakes the party what to do (the
//! portal is used under attack: those left in camp on its third turn are lost).

use super::*;
use crate::bridge::BridgeError;
use crate::play::Player;

/// The level of the intermezzo.
pub(crate) const INTERLUDE: &str = "INT_Main_A";
/// The camp's fire.
const CAMPFIRE: &str = "S_CAMP_INT_Campfire_29837405-038d-438b-89f5-8d0363f32e16";
/// How near the fire the party is in camp (the astral plane is a long way off).
const CAMP_WIDE: f64 = 80.0;
/// A bed of the camp.
const BED: &str = "S_CAMP_INT_Bed1_ce371fc0-35e4-4601-b641-42d6063d2c05";
/// The portal to the astral plane the ambush brings with it.
const PORTAL: &str = "S_INT_PortalToAstralPlane_Daisy_a3ee6e1e-78d6-4cd1-aa59-fb59ca27df96";
/// The party is in the astral plane.
const IN_ASTRAL: &str = "INT_EmperorRevealed_State_InAP_12cdb704-0a32-48e9-a4ac-d5c93888f98a";
/// The scene there is over (the portal back is put on stage).
pub(crate) const SCENE_OVER: &str = "INT_EmperorRevealed_Event_SceneComplete_2fa4811a-8757-40e7-a0bb-dc7e210dd6e6";
/// Through the portal, or on from it.
const THROUGH: Done = Done::Either(&Done::Flag(IN_ASTRAL), &Done::Flag(SCENE_OVER));
/// Where the Emperor shows himself.
const REVEAL: &str = "S_INT_EmperorRevealArea_f765db82-3fa8-4f4b-b92a-55bdc95fc1ba";
/// The Emperor agreed to be helped.
const HELPED: &str = "INT_EmperorRevealed_State_PlayerAgreedToHelpEmperor_a8997c32-e165-6e7c-888b-b5433c41a8d7";
/// The first of the four royal guards, who fall for the scene to end.
const GUARD: &str = "S_INT_GithRoyalGuard01_2a57207b-ce9a-4472-aea2-bb94722a9c59";
/// The royal guards.
const GUARDS: &[&str] = &[
    GUARD,
    "S_INT_GithRoyalGuard02_fd75dc6e-6a8d-4d9d-8cfc-ca4ff5da53d7",
    "S_INT_GithRoyalGuard03_b8492256-64d0-44a0-b289-eb8387b98f5f",
    "S_INT_GithRoyalGuard04_3cce9a81-6755-44ce-a391-77fe4ffb68e2",
];
/// The Emperor, whose fall ends the game (healed when hurt).
const EMPEROR: &[&str] = &["S_GLO_Emperor_73d49dc5-8b8b-45dc-a98c-927bb4e3169b"];
/// The four have fallen, and the Emperor has his say: set as the last of them falls.
const GUARD_FELL: &str = "INT_EmperorRevealed_Event_OrpheusNearlyDefeated_5c6065fb-0d96-44b4-9ffb-3e1bacc9e097";
/// The portal back to camp.
const WAY_BACK: &str = "S_INT_PortalFromAstralPlane_OrpheusChamber_d16098eb-cb90-4ef9-a66b-86eac687e547";

/// The pass that walks all of the astral plane's shore.
const SHORE_WALK: &str = "walk every corner of the astral plane's shore";
/// The hunt for what is left on it.
const SHORE_HUNT: &str = "strike down what is left on the astral plane's shore";

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // Act2b_INT_PreCamp.txt: the camp arrives by night; sleeping brings the ambush (the camp's own day's end).
    plain("sleep in the intermezzo's camp", INTERLUDE, Goal::Use(BED), Done::Either(&Done::There(PORTAL), &THROUGH)),
    // Act2b_INT_EmperorRevealed.txt: the portal is used in the first rounds of the fight; one use takes everybody.
    Objective { in_combat: Some(""), ..plain("flee through the astral portal", INTERLUDE, Goal::Use(PORTAL), THROUGH) },
    // Refusing the Emperor ends the game; so does his fall.
    Objective {
        // ("I'm not helping a mind flayer" holds "help" as well: what refuses is avoided first.)
        prefer: &["i will do it", "how do i help", "help", "stand with you", "ally", "agree", "trust"],
        avoid: &["die", "kill", "never", "monster", "attack", "refuse", "not helping", "no part", "i'm not"],
        guard: EMPEROR,
        // (Healed on the way: the guards attack as the talk ends.)
        rested: true,
        ..plain("hear the Emperor out", INTERLUDE, Goal::Reach(REVEAL, 2.0), Done::Either(&Done::Flag(HELPED), &Done::Flag(SCENE_OVER)))
    },
    // (Gone into healed: the party fell to them straight from the fight before, half its life gone.)
    Objective {
        avoid: &["attack"],
        focus: GUARDS,
        guard: EMPEROR,
        rested: true,
        ..plain("beat the royal guard", INTERLUDE, Goal::Reach(GUARD, 8.0), Done::Either(&Done::Flag(GUARD_FELL), &Done::Flag(SCENE_OVER)))
    },
    // (His gift, the Astral-Touched Tadpole, is communed with and never eaten: `dialog::allies` has the words. The steps here avoided every answer with
    // "tadpole" in it once: of what was left the first was "Eat it.", and the gift was gone before any companion could have it, 2026-12-20.)
    // (His talk begins by itself as the last guard falls, but is cut short where the host lies down just then: he is spoken to
    // once the host is up again. The party stood by for eight minutes, waiting for a scene that had come and gone.)
    Objective { avoid: &["attack", "kill"], ..plain("hear what the Emperor has to tell", INTERLUDE, Goal::Talk(EMPEROR[0]), Done::Flag(SCENE_OVER)) },
    // (The astral plane's shore walked in full and what is left on it struck down, before the way back is taken: the user, 2026-12-20, by its row of
    // the game's table, "9 INT ... INT_Main_A": "make sure that the bot fully code this to explore everything there kill all enemies there". The pass
    // walks to that area's ground alone, `explore::focus`, and the hunt takes the party's enemies in it and nobody else: the Emperor is none.)
    Objective {
        optional: true,
        avoid: &["attack", "kill"],
        guard: EMPEROR,
        needs: Some(&Done::Flag(SCENE_OVER)),
        ..plain(SHORE_WALK, INTERLUDE, Goal::Explore, Done::Either(&Done::GivenUp(SHORE_WALK), &Done::Near(CAMPFIRE, CAMP_WIDE)))
    },
    Objective {
        optional: true,
        avoid: &["attack", "kill"],
        guard: EMPEROR,
        needs: Some(&Done::Flag(SCENE_OVER)),
        ground: Ground::In(&["INT"]),
        ..plain(SHORE_HUNT, INTERLUDE, Goal::Hunt, Done::Either(&Done::GivenUp(SHORE_HUNT), &Done::Near(CAMPFIRE, CAMP_WIDE)))
    },
    plain("go back from the astral plane", INTERLUDE, Goal::Use(WAY_BACK), Done::Near(CAMPFIRE, CAMP_WIDE)),
    // The night goes on: the upkeep sleeps it through and leaves camp in the morning, for Rivington.
    plain("rest, then take the road to Rivington", INTERLUDE, Goal::Reach(CAMPFIRE, 5.0), Done::LeftLevel(INTERLUDE)),
];

/// Whether the party is in camp in the intermezzo, kept as the camp events would tell (the story's portals move the
/// party by script, telling nothing of the camp left or come back to): in camp is by its fire.
pub(crate) fn camp(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let near = player.bridge.distance(host, CAMPFIRE)?.is_some_and(|d| d < CAMP_WIDE);
    for member in std::iter::once(host.to_string()).chain(player.story.companions()) {
        let key = crate::bridge::osi::guid(&member).to_string();
        if near {
            player.state.camp.insert(key);
        } else {
            player.state.camp.remove(&key);
        }
    }
    Ok(())
}
