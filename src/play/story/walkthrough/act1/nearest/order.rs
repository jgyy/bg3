//! Which steps of the land are done after which others, however near they are.

use super::super::{after, kids, masterwork, side};

/// The steps that build on another done elsewhere, which no flag of the story asks for: each with the one it comes after.
pub(super) const AFTER: [(&str, &str); 34] = [
    // (Doni opens his hatch to whoever names the Dragon's Lair, which the boy saved from the harpies tells of: asked before him he only stared, was given up, and Mol was never met, 2026-12-26.)
    ("ask Doni for the Dragon's Lair", "hear the boy the harpies sang to"),
    ("go down Doni's hatch", "ask Doni for the Dragon's Lair"),
    ("meet Mol in the children's hideout", "go down Doni's hatch"),
    ("take the story the rescued boy wrote", "meet Mol in the children's hideout"),
    // (Meli hides the locket in the hideout once she got away with it, and Mattis has no trick left for the children's friend.)
    (kids::MELI_HELPED, kids::BARTH_JOINED),
    ("go down Doni's hatch", kids::MELI_HELPED),
    ("meet Mol in the children's hideout", kids::TRICK_SEEN),
    (kids::STASH_EMPTIED, "go down Doni's hatch"),
    ("climb out of the children's hideout", kids::STASH_EMPTIED),
    // (Nettie lets the party into the library the jar stands in, and minds a hand on it before.)
    ("take the parasite from the druids' library", "tell the healer Nettie of the parasite"),
    ("denounce Kagha before the druids", "find the shadow druids' letter in the swamp"),
    ("open Jergal's tomb", "put down the crypt's skeletons"),
    ("go to Volo's cage", "talk Volo's guard into giving him up"),
    ("see Volo out of his cage", "go to Volo's cage"),
    ("stand bare before the pain priest's strokes", "agree to the pain priest's penance"),
    ("take Zevlor's reward for the goblin hunt", "hear Halsin out in the grove"),
    ("slay the owlbear in its cave", "enter the owlbear's cave"),
    ("take the blacksmith's apprentice's plans from the cellar", "take the masterwork cellar's key"),
    ("take the infernal iron from the smith's cellar", "take the masterwork cellar's key"),
    ("unmask BOOOAL at the kuo-toa's altar and put the false god down", "climb down the cragged rock into the kuo-toa's cove"),
    ("sail on to the duergar's shore", "sail out on the Underdark's dark lake"),
    // (One visit to the furnace, with the bark and the blade: the bark alone was set into it, and the blade lay in the depths under the village yet, 2026-12-28.)
    (masterwork::FORGED, "take the plain greatsword from the spiders' depths"),
    // (The way up stands two metres from where the way down ends: left at once, the hag 322 m on never seen, 2026-12-27.)
    ("leave the hag's lair for the teahouse", "face Auntie Ethel in her lair"),
    // (The elder's duergar fight Nere at the party's side once his offer is taken; with the rubble the nearer of the two it was broken first, and four of the party stood against Nere's
    // men and the elder's, eleven of them, 2026-12-23.)
    ("break the cave-in over Nere", "take up the duergar elder's offer"),
    ("break the cave-in over Nere", "talk the runaway gnome Philomeen out of her runepowder"),
    (after::PUT_OUT_THE_EYE, "take up the duergar elder's offer"),
    ("step over the lava to the Ancient Forge's waypoint", "break the cave-in over Nere"),
    // (The Arcane Tower from without to its foot: each turret before what it looks down on, the mushrooms on the way down to the garden, and the bloom for the generator there.)
    ("shoot down the turret by the Arcane Tower's entrance", "shoot down the turret on the way to the Arcane Tower"),
    ("shoot down the first turret in the Arcane Tower's hall", "shoot down the turret by the Arcane Tower's entrance"),
    ("shoot down the second turret in the Arcane Tower's hall", "shoot down the first turret in the Arcane Tower's hall"),
    ("pick the Tongue of Madness on the Arcane Tower's first floor", "shoot down the second turret in the Arcane Tower's hall"),
    ("pick the Timmask spore on the Arcane Tower's first floor", "shoot down the second turret in the Arcane Tower's hall"),
    ("take a Sussur bloom from the Arcane Tower's garden", "pick the Timmask spore on the Arcane Tower's first floor"),
    ("take the other Sussur bloom from the Arcane Tower's garden", "pick the Timmask spore on the Arcane Tower's first floor"),
];

/// The like, where the one before is waited for only as long as it can be done: with the rubble down the duergar draw, so Thrinn has had her boots back before (where the party has them), and the
/// eye is out (where the elder asked for it).
pub(super) const AFTER_WHERE_OPEN: [(&str, &str); 8] = [
    ("break the cave-in over Nere", side::forge::BOOTS_BACK),
    ("break the cave-in over Nere", after::PUT_OUT_THE_EYE),
    (after::PUT_OUT_THE_EYE, side::forge::BOOTS_BACK),
    // (The way up is by the way in: with the hag beaten in her teahouse it was taken before Mayrina's cage was opened, 2026-12-30.)
    ("leave the hag's lair for the teahouse", "pull the lever of Mayrina's pen"),
    ("leave the hag's lair for the teahouse", "hear Mayrina out in the lair"),
    ("leave the hag's lair for the teahouse", "take the wand of Mayrina's husband from the hag's workshop"),
    ("leave the hag's lair for the teahouse", "camp in the hag's lair"),
    // (The platform goes up for the cave, with what was cast on it: at the sixth level from Grym on, the party went over with the mace left lying, 2026-12-30.)
    (crate::play::story::gear::forge::TO_THE_CAVE, side::forge::TAKES_MACE),
];
