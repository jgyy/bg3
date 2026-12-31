//! Plans for the hard fights, whatever brought them on: who is struck first, and who is left alone while others stand.
//! A fight is told by who stands in it, so a lair walked into while exploring is fought as well as one the story leads
//! to. The enemies are named by (parts of) their story names; the sources are the story's scripts and bg3.wiki.

use std::time::{Duration, Instant};

use super::kit::LIGHTNING_WARD;
use super::tactics::{self, Foe};
use super::LOG;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::gear::forge::{self, ANVIL, GRYM, HAMMER, VALVE};
use crate::play::story::walkthrough::Objective;
use crate::play::{Player, Step};

/// A hard fight's plan.
struct Plan {
    /// a part of the name of the enemy that tells the fight
    marks: &'static str,
    /// those struck first, in this order (parts of names)
    focus: &'static [&'static str],
    /// those not struck while anybody else stands (charmed, petrified, or to be spared)
    spare: &'static [&'static str],
}

/// What Mizora sets on Duke Ravengard in the Iron Throne.
const SPIDERLING: &str = "S_IRN_Mizora_Spiderling";

/// The plans, by the enemy that tells each fight.
const PLANS: &[Plan] = &[
    // (The phase spiders' matriarch hatches more from the eggs about her: she falls first, her ettercaps after.)
    Plan { marks: "S_FOR_Bottomless_SpiderQueen", focus: &["S_FOR_Bottomless_SpiderQueen", "S_FOR_Bottomless_Ettercap"], spare: &[] },
    // (True Soul Nere turns minds: struck first.)
    Plan { marks: "S_UND_TheDrowNere", focus: &["S_UND_TheDrowNere"], spare: &[] },
    // (The inquisitor parries blows and punishes saves: his four officers first.)
    Plan { marks: "S_CRE_Templar_", focus: &["S_CRE_SecurityOfficer01", "S_CRE_SecurityOfficer02", "S_CRE_IntelligenceOfficer03", "S_CRE_IntelligenceOfficer04", "S_CRE_Templar_"], spare: &[] },
    // (The hag's illusions burst at any harm: the hag herself first; the masked thralls can be saved.)
    Plan { marks: "S_HAG_Hag_c457d064", focus: &["S_HAG_Hag_c457d064"], spare: &["S_HAG_Hag_MaskedVictim"] },
    // (The gnoll flind rallies her pack: she first, then Yeenoghu's fang and the archers.)
    Plan { marks: "S_PLA_ConflictedFlind_Boss", focus: &["S_PLA_ConflictedFlind_Boss", "S_PLA_ConflictedFlind_Gnoll_FangOfYeenoghu", "S_PLA_ConflictedFlind_Gnoll_Ranger"], spare: &[] },
    // (Priestess Gut calls for help: down before the call.)
    Plan { marks: "S_GOB_GoblinPriest_b983c336", focus: &["S_GOB_GoblinPriest_b983c336"], spare: &[] },
    // (The spectator's rays: all on it; the drow it turned to stone are left stone.)
    Plan { marks: "S_UND_PetrifiedDrow_Spectator", focus: &["S_UND_PetrifiedDrow_Spectator"], spare: &["S_UND_PetrifiedDrow_Wizard", "S_UND_PetrifiedDrow_Warrior"] },
    // The first act's other single foes whose fights are told by one name (bg3.wiki; Act1_UND_Bulette.txt, Act1_UND_KuoToaGod.txt, Act1_FOR_OwlBear*.txt):
    // the Underdark's bulette (it makes for monstrosities first and the hook horror hunter and the minotaur join its fight at two of its zones: down first);
    // BOOOAL, the redcap the kuo-toa worship (three attacks a turn, cannot be knocked out; his zealots are level 2 and fall after him); the owlbear of
    // the cave (the cub and the egg on its nest are never struck: the cub becomes the party's); Dror Ragzlin on his throne (the camp's war ends with him).
    Plan { marks: "S_UND_Bulette_3079", focus: &["S_UND_Bulette_3079"], spare: &[] },
    Plan { marks: "S_UND_KuoToaGod_BOOOAL", focus: &["S_UND_KuoToaGod_BOOOAL"], spare: &[] },
    Plan { marks: "S_FOR_OwlBear_e903a41f", focus: &["S_FOR_OwlBear_e903a41f"], spare: &["S_FOR_OwlBear_Cub", "S_FOR_OwlBear_Egg"] },
    Plan { marks: "S_GOB_GoblinKing_11337af0", focus: &["S_GOB_GoblinKing_11337af0"], spare: &[] },
    // The second act (battles-act2.md): Marcus before his flying ghouls (only his fall counts); the Harpers' waves'
    // archers and wraiths; Yurgir before his merregons; the necromancer among the Nightsong's prison's skeletons.
    Plan { marks: "S_HAV_FlamingSpy", focus: &["S_HAV_FlamingSpy", "S_HAV_FlyingGhoul"], spare: &[] },
    Plan { marks: "S_HAV_Wave", focus: &["ShadowCursed_Ranger", "_Wraith_"], spare: &[] },
    Plan { marks: "S_GLO_Orthon", focus: &["S_GLO_Orthon", "S_SHA_Merregon"], spare: &[] },
    Plan { marks: "S_SHA_NightsongPrison_Skeleton", focus: &["S_SHA_Necromancer_5365"], spare: &[] },
    // Ketheric on the roof (under two fifths is enough), then in the colony: his flayers, devourers and necromites
    // before him (and before the Apostle of Myrkul).
    Plan { marks: "S_MOO_RoofNecromite", focus: &["S_MOO_Ketheric"], spare: &[] },
    Plan { marks: "S_COL_Showdown", focus: &["Mindflayer", "IntDev", "Necromite", "S_MOO_Ketheric"], spare: &[] },
    // Moonrise's Z'rell, the tollhouse's faces (not its master), Malus Thorm, the brewer's drowned, the colony's
    // pod flayers, and Oliver's shadows (never Oliver's own).
    Plan { marks: "S_MOO_Executioner_8e75", focus: &["S_MOO_Executioner_8e75", "S_MOO_ExecutionerOgre"], spare: &[] },
    Plan { marks: "S_TWN_Tollhouse_TollhouseMaster", focus: &["S_TWN_Tollhouse_Face_"], spare: &["S_TWN_Tollhouse_TollhouseMaster"] },
    // ("Non-Invasive Procedure" is the surgeon dead before he operates once: he falls before his nurses.)
    Plan { marks: "S_TWN_Hospital_Surgeon", focus: &["S_TWN_Hospital_Surgeon", "ZealousAssistant"], spare: &[] },
    Plan { marks: "S_TWN_Distillery_Brewer", focus: &["Brewer_Zombie", "S_TWN_Distillery_Brewer_4d9e"], spare: &[] },
    Plan { marks: "S_COL_TadpolingCentre", focus: &["TadpolingCentre_Mindflayer"], spare: &[] },
    // The colony's top level (bg3.wiki "Death Shepherd", "Kressa Bonedaughter"): the necromancy room's Death Shepherd raises every fallen undead at half its life each
    // round ("No Rest for the Wicked") and shields himself with Necrotic Veil, so he falls before the rest (his winged ghouls and the skeleton casters and archer
    // after him: the raised and the zombies are the long part and are left for last); in the barracks the Mistress of Souls (Bone Chill stops healing, Fireball,
    // Incubate Death) falls before her three skull lashers.
    Plan {
        marks: "S_COL_NecromancerRoom",
        focus: &["NecromancerRoom_DeathShepherd", "NecromancerRoom_Ghoul_Flying", "NecromancerRoom_TadpoledSkeleton_Caster", "NecromancerRoom_TadpoledSkeleton_Ranger"],
        spare: &[],
    },
    // (Mizora's spiderlings in the Iron Throne burst where they fall, for 3d6 of fire on all about them, and go for the duke alone: never struck
    // down beside him.)
    Plan { marks: SPIDERLING, focus: &["S_IRN_Guard_"], spare: &[SPIDERLING] },
    // (The brain in its own mind, and its hit proxies: see `super::mind`. Its helper cannot die.)
    Plan { marks: "S_END_MindBrain", focus: &["S_END_MindBrain", "S_END_Netherbrain_HitboxProxy"], spare: &["S_END_MindBattleHelper"] },
    // (Moonrise's prison as the towers are stormed: the Masters of Souls throw fireballs and call a necromite up every turn, the shepherd raises the fallen; the necromites after them.)
    Plan { marks: "S_MOO_Assault_Prison", focus: &["Assault_PrisonMasterOfSouls", "Assault_PrisonDeathShepard"], spare: &[] },
    Plan { marks: "S_COL_Barracks", focus: &["Barracks_MistressOfSouls", "Barracks_SkullLasher"], spare: &[] },
    Plan { marks: "OliverShadow", focus: &["MomShadow", "DadShadow", "Owlbear"], spare: &["S_SCL_OliversDiary_OliverShadow"] },
    // Ptaris, grown from the egg, in the Lodge's docks: he makes an image of each of the party every round, and an image that strikes
    // makes another; they shrug off most harm and he none (the party struck at the images, never at him, and fell; bg3.wiki).
    Plan { marks: "S_LOW_GithKid", focus: &["S_LOW_GithKid"], spare: &[] },
    // The Farslayer of Bhaal at the chasm before the temple: after six rounds of his chant a Power Word Kill falls on whoever of the
    // party is within 55 m, and his death sends the dozen and more who lie in wait about him away (Act3b_LOW_BhaalApproach.txt,
    // bg3.wiki). (The party traded shots with his cultists over the chasm, never with him, and was cut down, 2026-12-16.)
    Plan { marks: "S_LOW_UndercityRuins_Cultist_Sniper", focus: &["S_LOW_UndercityRuins_Cultist_Sniper"], spare: &[] },
    // The House of Grief's cloister (Act3b_LOW_SharGrotto.txt, bg3.wiki "Viconia DeVir/Combat"): the sentry and the fidelians cast darkness, the
    // Justiciar and the crusaders hold the strength, the trainees are chaff; Viconia is immortal while Shadowheart is by (she is "defeated" at one
    // hit point), so she is left for last, however many blows she is struck at.
    Plan {
        marks: "S_LOW_Viconia_b1ea974d",
        focus: &["S_LOW_GrottoSentry", "S_LOW_SwayedDarkJusticiar", "S_LOW_ViconiaCultist", "S_LOW_OptionalCultist", "S_LOW_LossDoorGuard", "S_LOW_GrottoCheckpointGuard"],
        spare: &[],
    },
    // Orin in Bhaal's temple (Act3_GEN_OrinsAbduction.txt, bg3.wiki "Orin/Combat"): the achievement "First Blood" is killing her while her six reapers still
    // chant, so they are left alone (not struck, not silenced, not pushed) until she has fallen; her stripped shield (`arts::shield`) and the Death's Heads
    // are what stands between.
    Plan { marks: "S_GLO_Orin_bf24e0ec", focus: &["S_GLO_Orin_bf24e0ec"], spare: &["S_LOW_BhaalTemple_Reaper_"] },
    // Ansur in the Wyrmway's sanctum (Act3_WYR_Wyrmway.txt): the dragon himself first, his skeletons after ([`without_ansur`] leaves him be a while).
    Plan { marks: ANSUR, focus: &[ANSUR], spare: &[] },
];

/// The part of Ansur's name that tells the fight in the Wyrmway's sanctum (the skeletal dragon).
pub(crate) const ANSUR: &str = "S_WYR_SkeletalDragon_67770922";
/// What his name and those of the parts of him that are struck for him (his head, his legs: `S_WYR_SkeletalDragon_HitProxy_Head`...) begin with; his
/// skeletons (`S_WYR_SkeletonDragon_Minion_01`...) are none of him.
const ALL_OF_ANSUR: &str = "S_WYR_SkeletalDragon_";
/// The status Ansur flies under: the achievement "Crash Landing" is his being knocked out of it (`DRAGON_SKELETAL_FLIGHTSTATE_INTERRUPTED`, applied
/// when the flight state ends by an incapacitation, a stun, a fall prone, or his death: GLO_Achievements_Gustav.txt, Quest40).
const ALOFT: &str = "DRAGON_SKELETAL_FLIGHTSTATE";
/// The achievement for having him fall out of the air.
pub(crate) const CRASH_LANDING: &str = "Crash Landing";
/// The share of his hit points Ansur is left at, on the ground, before the party leaves him be to take wing.
const LEFT_ON_THE_GROUND: f64 = 0.25;
/// The share of them from which on no blast is to catch him there: one takes life off him for every part of him it touches (a fireball and a cone of cold
/// took 190 of his 279 hit points in one round, 2026-12-23): never, then.
const NO_BLASTS: f64 = 1.0;
/// For how many rounds he is left be, at most, before he is struck down all the same (the story must go on).
const WAITS: i64 = 7;
/// What the fight's ledger holds once Ansur has been left be: the round it began in follows.
const LEFT_BE: &str = "left be from round ";

/// Parts of the names of those the game calls enemies in a fight they have no part in, who are not struck even when nobody else is
/// left: Cazador's other spawn, held in the runes of his ritual (the story keeps them from fighting, and they go free after it).
const BYSTANDERS: [&str; 2] = ["S_WYR_VampireSpawns_", "S_LOW_CazadorsPalace_RitualRoom_Spawn_"];

/// Whether `name` is one of the [`BYSTANDERS`]: not once any of its lot has struck one of the party (`strikers`, by their full names: the
/// spawn in the ritual room went for the party at the camp's night, and the party, finding no enemy in sight, ended its turns while they struck).
pub(super) fn bystander(name: &str, strikers: &std::collections::BTreeSet<String>) -> bool {
    BYSTANDERS.iter().any(|part| name.contains(part) && !strikers.iter().any(|s| s.contains(part)))
}

/// The plan of the fight these enemies are in, if it has one.
fn plan(foes: &[Foe]) -> Option<&'static Plan> {
    PLANS.iter().find(|p| foes.iter().any(|f| f.name.contains(p.marks)))
}

/// Captives a hand frees in the fights nothing of the walkthrough leads to: a part of the name of an enemy that tells the fight,
/// and who is freed. (Volo at the Grey Harbour docks: Act3b_LOW_VoloFate.txt has the agitator drop his torch on the trail of spirits
/// to the smokepowder cart Volo is tied to as soon as the talk ends, however it ends; help, or the chair's end, unties him.)
const CAPTIVES: &[(&str, &str)] = &[("S_LOW_VoloFate_", "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa")];

/// Who is to be freed in the fight against `foes`, if anybody is (see [`CAPTIVES`]).
pub(super) fn captives(foes: &[Foe]) -> impl Iterator<Item = &'static str> + '_ {
    CAPTIVES.iter().filter(|(marks, _)| foes.iter().any(|f| f.name.contains(marks))).map(|(_, who)| *who)
}

/// The names of `foes` the plan of their fight has struck first, in its order.
pub(super) fn first(foes: &[Foe]) -> Vec<String> {
    let Some(plan) = plan(foes) else { return Vec::new() };
    plan.focus.iter().flat_map(|part| foes.iter().filter(move |f| f.name.contains(part)).map(|f| f.name.clone())).collect()
}

/// Parts of the names of those whose fall ends the fight about them, everybody else leaving it: the Farslayer of Bhaal, on his ledge over the Undercity's ruins. (The party held back by its own
/// leash and walked to and fro below him for ten rounds, seventeen in the fight it lost, while his patrols came one after another; the round he fell, four enemies out of five were gone, 2026-12-31.)
const ENDS_IT: [&str; 1] = ["S_LOW_UndercityRuins_Cultist_Sniper"];

/// Where he stands whose fall ends the fight against `foes`, if there is one (see [`ENDS_IT`]): the party makes for him together.
pub(super) fn made_for(foes: &[Foe]) -> Option<Pos> {
    foes.iter().find(|f| f.hp > 0 && ENDS_IT.iter().any(|part| f.name.contains(part))).map(|f| f.at)
}

/// Names of those who burst where they fall, over five metres about them (a Steel Watcher: four twelve-sided dice and twenty-six,
/// bg3.wiki/wiki/Steel_Watcher_(creature)).
const BURSTS: [&str; 2] = ["SteelWatch", "DockWatchers"];

/// Whether the enemy `name` bursts where it falls (see [`BURSTS`]).
pub(super) fn bursts(name: &str) -> bool {
    BURSTS.iter().any(|part| name.contains(part))
}

/// `foes` without those whom one who fights hand to hand (`beside`) leaves to the others while anybody else stands: whoever bursts
/// where it falls. (Struck down in the first round with the whole party about it, one at the Counting House took 241 hit points off
/// the four, more than all its guards together, 2026-12-16.)
pub(super) fn without_bursting(foes: Vec<Foe>, beside: bool) -> Vec<Foe> {
    let bursts = |f: &Foe| bursts(&f.name);
    if !beside || foes.iter().all(bursts) {
        return foes;
    }
    foes.into_iter().filter(|f| !bursts(f)).collect()
}

/// `foes` without those the plan of their fight leaves alone while anybody else stands.
pub(super) fn without_spared(foes: Vec<Foe>) -> Vec<Foe> {
    let Some(plan) = plan(&foes) else { return foes };
    let spared = |f: &Foe| plan.spare.iter().any(|part| f.name.contains(part));
    if foes.iter().all(spared) {
        return foes;
    }
    foes.into_iter().filter(|f| !spared(f)).collect()
}

/// `foes` without what of Ansur is not to be struck while he stands on the ground with `share` of his life: his parts first (which keeps every blast
/// off him, and leaves him to single blows), then he himself.
fn spared_on_the_ground(foes: Vec<Foe>, share: f64) -> Vec<Foe> {
    let left = |f: &Foe| f.name.contains(ALL_OF_ANSUR) && share <= if f.name.contains(ANSUR) { LEFT_ON_THE_GROUND } else { NO_BLASTS };
    foes.into_iter().filter(|f| !left(f)).collect()
}

/// `foes` without Ansur while he stands on the ground at three tenths of his life or less, for up to [`WAITS`] rounds: the achievement "Crash Landing" is his being knocked
/// out of the air (or struck down there), which only a dragon that takes wing can be, and killed on the ground he never does (bg3.wiki, guides: "do not kill him
/// before he flies"). While he is aloft every blow of the party goes at him. (Where he is the only enemy left he is left be all the same: the party strikes nobody.
/// Left be with all his parts, and out of every blast, which spares who is no enemy to strike: only he himself was, and a fireball at his leg and a cone of cold at
/// his head felled him on the ground in the third round, 2026-12-23.)
pub(super) fn without_ansur(player: &mut Player, foes: Vec<Foe>) -> Result<Vec<Foe>, BridgeError> {
    let Some(ansur) = foes.iter().find(|f| f.name.contains(ANSUR)).map(|f| f.name.clone()) else { return Ok(foes) };
    if player.steam.on_the_account(CRASH_LANDING) || player.bridge.has_status(&ansur, ALOFT)? {
        return Ok(foes);
    }
    let (Some(hp), Some(max)) = (player.bridge.hitpoints(&ansur)?, player.bridge.max_hitpoints(&ansur)?) else { return Ok(foes) };
    let share = if max > 0 { hp as f64 / max as f64 } else { 1.0 };
    if share > LEFT_ON_THE_GROUND {
        return Ok(spared_on_the_ground(foes, share));
    }
    let round = player.state.round;
    let since = player.combat.used.iter().find(|(who, _)| *who == ansur).and_then(|(_, what)| what.strip_prefix(LEFT_BE)?.parse::<i64>().ok());
    let since = since.unwrap_or_else(|| {
        player.combat.used.insert((ansur.clone(), format!("{LEFT_BE}{round}")));
        round
    });
    if round - since >= WAITS {
        return Ok(foes);
    }
    // (Nothing struck at him is a round the party has not stood idle in: it is not walked off from.)
    player.combat.strikes(round);
    Ok(spared_on_the_ground(foes, share))
}

/// Whether what comes back only with a rest is kept for later in a fight against `foes`: a fighter's second action, for the one round Ansur is aloft in
/// (it went on his skeleton in the first, and he came down with forty hit points left, 2026-12-23). The cleric's guardians are not called about him then
/// either: they burn every part of him that is near, and would fell him on the ground.
pub(super) fn kept_for_the_air(player: &Player, foes: &[Foe], t: &mut super::Turn) -> Result<bool, BridgeError> {
    let Some(ansur) = foes.iter().find(|f| f.name.contains(ANSUR)) else { return Ok(false) };
    if player.steam.on_the_account(CRASH_LANDING) || player.bridge.has_status(&ansur.name, ALOFT)? {
        return Ok(false);
    }
    if let Some(knows) = &mut t.knows {
        knows.retain(|spell| *spell != tactics::GUARDIANS);
    }
    Ok(true)
}

/// The status Grym glows with while the lava has him hot: without it nothing harms him.
const GLOWING: &str = "UND_ADAMANTINEGOLEM_SUPERHEATED";
/// The game's flag on a lever that is not to be moved now.
const BLOCKED: &str = "GLO_Lever_State_Blocked_473cad6c-a161-43ca-b1ed-8f9d4cb5ea57";
/// How far beyond its walk one still gets to the valve, in metres.
const BY_THE_VALVE: f64 = 2.5;

/// Has `who` let the lava in again where Grym, the Adamantine Forge's guardian, has cooled: he takes harm only while he glows. (Struck
/// nine rounds long with 40 of his 210 hit points left, he took none, the valve two metres off, 2026-12-22.) Where the hammer is meant for him
/// it is let in every round (`kept`): it runs for two, and he glows only if a turn of his begins in it. (Let run dry while he glowed, it had him
/// cooled on the anvil's dry island for the nine rounds in which he killed the party, 2026-12-22.)
pub(super) fn valve(player: &mut Player, who: &str, t: &mut super::Turn, foes: &[Foe], movement: f64, kept: bool) -> Result<bool, BridgeError> {
    let wanted = stands(foes) && t.actions > 0 && (kept || !player.bridge.has_status(GRYM, GLOWING)?);
    if !wanted || !player.bridge.distance(who, VALVE)?.is_some_and(|d| d <= movement + BY_THE_VALVE) || !works(player, who, t, VALVE)? {
        return Ok(false);
    }
    log_info!(LOG, "{who} turns the valve: only the lava makes Grym one to harm");
    Ok(true)
}

/// Whether Grym is among `foes`.
pub(super) fn stands(foes: &[Foe]) -> bool {
    foes.iter().any(|f| same(&f.name, GRYM))
}

/// Has `who` work `part` of the forge (its valve or its lever), once a round, whoever does it: whether it was free to be worked. (All four
/// turned the valve in one and the same moment, round after round, and had no action left for a blow, 2026-12-22.)
fn works(player: &mut Player, who: &str, t: &mut super::Turn, part: &str) -> Result<bool, BridgeError> {
    let once = (part.to_string(), player.state.round.to_string());
    if player.combat.used.contains(&once) || player.bridge.flag(BLOCKED, part)? {
        return Ok(false);
    }
    player.combat.used.insert(once);
    player.bridge.use_item(who, part, "bg3bot_forge")?;
    t.actions -= 1;
    t.doing = Some(super::Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: super::QUIET_TIME, charged: None, deed: super::Deed::Quiet, action: false, at: None });
    Ok(true)
}

/// How near the anvil Grym stands under the hammer, and how far from it one of the party is safe, in metres (the blow reaches three: at 4.4 it
/// hit the cogwheels and not him).
const UNDER: (f64, f64) = (3.4, 4.5);
/// The hit points with which one of the party lives through the hammer's blow (12d8 and 15, blunt: 69 as a rule, more than 87 once in a hundred), raging and not: rage takes half of
/// it. (Held to need 100, Lae'zel stood on the anvil with 98 beside him, the hammer hung over them, and the fight was lost in its seventeenth round, 2026-12-25.)
const LIVES: (i64, i64) = (45, 88);
/// The hit points of Grym's the hammer takes with hardly a doubt while he glows: 138 as a rule, under 105 once in fifty. (Held back at 97 of them for the sake of Lae'zel's 19, it hung over him for
/// seven rounds more, 2026-12-30.)
const ENDS: i64 = 105;
/// The hit points of his at which the blows of all the party fell him within a round or two, wherever he stands.
const WORN_DOWN: i64 = 75;
/// The height over which one stands on dry ground while the lava runs, in metres: its bed lies at -21, the anvil's island and the daises at -20.
const DRY: f64 = -20.5;
/// How near its lever one stands who brings the hammer down, in metres.
const BY_THE_LEVER: f64 = 5.0;

/// Whether the fight for `objective` against `foes` is Grym's, with the hammer to be used on him.
pub(super) fn hammered(objective: Option<&Objective>, foes: &[Foe]) -> bool {
    objective.is_some_and(forge::hammered) && stands(foes)
}

/// How long those by the hammer's lever wait for the one on the anvil to fall into its rage.
const RAGES_IN: Duration = Duration::from_secs(4);
/// The spells laid on by touch that nobody leaves its post for.
const BY_TOUCH: [&str; 2] = ["Target_CureWounds", LIGHTNING_WARD.0];

/// What `who` does at its post before all else, in Grym's fight with the hammer: whoever draws him on rages first (a blow of his does 29 to her calm and 10 to her raging, and
/// she bears the hammer so), then the hammer comes down, or the valve is turned. Nobody walks off to lay hands on somebody. (Shadowheart went onto the anvil for a ward and stood
/// under the hammer from the first round on: it never came down, and the slashes that took six of his 210 hit points each lost the fight in its fifteenth, 2026-12-25.)
pub(super) fn at_the_post(player: &mut Player, who: &str, t: &mut super::Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if let Some(knows) = &mut t.knows {
        knows.retain(|spell| !BY_TOUCH.contains(spell));
    }
    let drawer = standing(player)?.into_iter().next().map(|(_, member)| member);
    let calm = match &drawer {
        Some(drawer) => tactics::rager(player, drawer)? && !tactics::raging(player, drawer)?,
        None => false,
    };
    let draws = drawer.as_deref().is_some_and(|drawer| same(drawer, who));
    if draws && calm && t.bonus > 0 {
        if let Some(rage) = tactics::rage(player, who, t)? {
            return super::closing::take_bonus(player, who, t, rage).map(Some);
        }
    }
    if draws {
        if t.held_back && t.actions == 0 {
            (t.bonus, t.spared) = (t.bonus.max(t.spared), 0);
        }
        if let Some(step) = steps_out(player, who, t, foes)? {
            return Ok(Some(step));
        }
    }
    if hammer(player, who, t, foes)? || valve(player, who, t, foes, 1.0, true)? {
        return Ok(Some(Step::Acted("worked the forge against Grym".into())));
    }
    // (The one on the anvil is about to step out: the lever is not left before.)
    if let Some(drawer) = drawer.as_deref().filter(|_| !draws && t.actions > 0) {
        let by_it = player.bridge.distance(who, HAMMER)?.is_some_and(|d| d <= BY_THE_LEVER);
        let since = t.awaits.get_or_insert_with(Instant::now).elapsed();
        if by_it && since < STEPS_OUT && held_up(player, drawer, foes)? && player.bridge.resource(drawer, "BonusActionPoint", 0)?.is_some_and(|left| left >= 1.0) && has_mists(player, drawer)? {
            return Ok(Some(Step::Waited("the hammer waits for the one on the anvil to step out".into())));
        }
    }
    if !draws && calm && t.actions > 0 && player.bridge.distance(who, HAMMER)?.is_some_and(|d| d <= BY_THE_LEVER) {
        let round = player.state.round;
        let since = match player.story.gear.forge.held {
            Some((of, since)) if of == round => since,
            _ => player.story.gear.forge.held.insert((round, Instant::now())).1,
        };
        if since.elapsed() < RAGES_IN {
            return Ok(Some(Step::Waited("the hammer waits for the one on the anvil to rage".into())));
        }
    }
    Ok(None)
}

/// The lever's dais, where one out from under the hammer steps to: dry ground, and Grym comes to it through the lava.
const DAIS: Pos = [-557.0, -20.33, 221.4];
/// The steps through the mists, which draw no free blow of his, and how far they go, in metres.
const MISTS: ([&str; 5], f64) =
    (["Target_MistyStep_Githyanki", "Target_UNI_MistyStep_NightWalkers", "Target_UNI_MistyStep_DrowCommander_Amulet", "Target_WYR_Circus_TeleportBoots_MistyStep", "Target_MistyStep"], 18.0);
/// How long those by the lever wait for the one on the anvil to strike and step out.
const STEPS_OUT: Duration = Duration::from_secs(15);

/// Whether the hammer hangs over Grym, glowing, and over `drawer`, whom it would fell and he would outlive.
fn held_up(player: &mut Player, drawer: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    let under = match foes.iter().find(|f| same(&f.name, GRYM)).map(|f| f.at) {
        Some(at) => flat_distance(at, ANVIL) <= UNDER.0,
        None => player.bridge.position(GRYM)?.is_some_and(|at| flat_distance(at, ANVIL) <= UNDER.0),
    };
    if !under || !player.bridge.has_status(GRYM, GLOWING)? || player.bridge.hitpoints(GRYM)?.is_none_or(|hp| hp <= ENDS) {
        return Ok(false);
    }
    let needs = if tactics::raging(player, drawer)? { LIVES.0 } else { LIVES.1 };
    Ok(player.bridge.position(drawer)?.is_some_and(|at| flat_distance(at, ANVIL) < UNDER.1) && player.bridge.hitpoints(drawer)?.is_some_and(|hp| hp > 0 && hp < needs))
}

/// The step through the mists `who` has yet, with what it costs (None where its bonus action is spent, or it knows none).
fn mists(player: &Player, who: &str, t: &super::Turn) -> Result<Option<(&'static str, super::budget::Cost)>, BridgeError> {
    for spell in MISTS.0.into_iter().filter(|spell| t.bonus > 0 && !t.used.iter().any(|u| u == spell)) {
        if let Some(cost) = super::can_cast(player, who, t, spell, 0.0)? {
            return Ok(Some((spell, cost)));
        }
    }
    Ok(None)
}

/// Whether `drawer` knows a step through the mists and has not made it since its last rest.
fn has_mists(player: &Player, drawer: &str) -> Result<bool, BridgeError> {
    for spell in MISTS.0 {
        let cost = player.combat.costs.of(spell);
        if player.bridge.has_spell(drawer, spell)? && super::budget::payable(player, drawer, spell, &cost, 0.0)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the hammer's lever has somebody by it, other than `drawer`, with an action left to pull it.
fn manned(player: &mut Player, drawer: &str) -> Result<bool, BridgeError> {
    for (_, member) in standing(player)? {
        if !same(&member, drawer) && player.bridge.distance(&member, HAMMER)?.is_some_and(|d| d <= BY_THE_LEVER) && player.bridge.resource(&member, "ActionPoint", 0)?.is_some_and(|left| left >= 1.0) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Has `drawer`, on the anvil with Grym and too hurt to live through the hammer, strike all it has and then step out from under it through the mists, onto the lever's dais: the hammer comes down
/// the same round. The step, or None where it goes on with its blows, its bonus action kept from everything else meanwhile. (He was fought by one alone for fourteen rounds, down twice, with the
/// hammer over them both and three of the party by its lever with nothing to do, 2026-12-30.)
fn steps_out(player: &mut Player, drawer: &str, t: &mut super::Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if !held_up(player, drawer, foes)? || !manned(player, drawer)? {
        return Ok(None);
    }
    let Some((spell, cost)) = mists(player, drawer, t)? else { return Ok(None) };
    if t.actions > 0 && !t.held_back {
        t.held_back = true;
        (t.bonus, t.spared) = (0, t.bonus);
        return Ok(None);
    }
    let Some(at) = player.bridge.valid_position(DAIS, 2.0, drawer)?.filter(|at| flat_distance(*at, ANVIL) > UNDER.1) else { return Ok(None) };
    log_info!(LOG, "{drawer} steps out from under the hammer with {spell}, for it to come down on Grym");
    t.used.push(spell.to_string());
    super::arts::cast_at(player, drawer, t, spell, &cost, at)?;
    Ok(Some(Step::Acted("stepped out from under the hammer".into())))
}

/// Those of the party who stand, and how far from the anvil, the nearest first.
fn standing(player: &mut Player) -> Result<Vec<(f64, String)>, BridgeError> {
    let mut standing: Vec<(f64, String)> = Vec::new();
    for member in crate::play::story::party(player)? {
        let Some(off) = player.bridge.position(&member)?.map(|at| flat_distance(at, ANVIL)) else { continue };
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            standing.push((off, member));
        }
    }
    standing.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(standing)
}

/// Has `who` bring the forge's hammer down on Grym where he glows and stands under it, nobody of the party by him whom it would fell.
fn hammer(player: &mut Player, who: &str, t: &mut super::Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    // (The party draws him on or waits for him: it is not walked off from.)
    player.combat.strikes(player.state.round);
    // (Halted, he would not come.)
    if let Some(knows) = &mut t.knows {
        knows.retain(|spell| !spell.contains("Command_Halt"));
    }
    let Some(off) = foes.iter().find(|f| same(&f.name, GRYM)).map(|f| flat_distance(f.at, ANVIL)) else { return Ok(false) };
    if t.actions == 0 || off > UNDER.0 || !player.bridge.has_status(GRYM, GLOWING)? || !player.bridge.distance(who, HAMMER)?.is_some_and(|d| d <= BY_THE_LEVER) {
        return Ok(false);
    }
    // (Whoever it fells with the blow that ends the fight is helped up after it.)
    let last = player.bridge.hitpoints(GRYM)?.is_some_and(|hp| hp <= ENDS);
    for member in crate::play::story::party(player)? {
        if !last && player.bridge.position(&member)?.is_some_and(|at| flat_distance(at, ANVIL) < UNDER.1) {
            let needs = if tactics::raging(player, &member)? { LIVES.0 } else { LIVES.1 };
            if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp < needs) {
                return Ok(false);
            }
        }
    }
    let works = works(player, who, t, HAMMER)?;
    if works {
        log_info!(LOG, "{who} brings the hammer down on Grym, {off:.1} m from the anvil's middle, with {} hit points left", player.bridge.hitpoints(GRYM)?.unwrap_or(0));
    }
    Ok(works)
}

/// `foes` for `who` in that fight: Grym goes for whoever hit him last, so only one strikes at him: whoever stands nearest the anvil, to whom he
/// comes under the hammer; and where he has cooled on dry ground the next nearest, on the lever's dais, on the way to whom he is in the lava again.
pub(super) fn drawn(player: &mut Player, who: &str, foes: Vec<Foe>) -> Result<Vec<Foe>, BridgeError> {
    // (Nearly felled, nobody has to draw him anywhere: all who reach him strike.)
    if player.bridge.has_status(GRYM, GLOWING)? && player.bridge.hitpoints(GRYM)?.is_some_and(|hp| hp <= WORN_DOWN) {
        return Ok(foes);
    }
    let standing = standing(player)?;
    let dry = foes.iter().any(|f| same(&f.name, GRYM) && f.at[1] > DRY) && !player.bridge.has_status(GRYM, GLOWING)?;
    let draws = draws(&standing, dry).is_none_or(|member| same(member, who));
    Ok(foes.into_iter().filter(|f| draws || !same(&f.name, GRYM)).collect())
}

/// Who of those `standing`, the nearest to the anvil first, draws Grym on; `dry`: he has cooled, and no lava about him.
fn draws(standing: &[(f64, String)], dry: bool) -> Option<&String> {
    standing.get(usize::from(dry && standing.len() > 1)).map(|(_, member)| member)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A foe by its name.
    fn foe(name: &str) -> Foe {
        Foe { name: name.into(), distance: 1.0, hp: 10, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn ansur_is_left_be_with_all_his_parts_and_his_skeletons_are_not() {
        let there = || vec![foe("S_WYR_SkeletalDragon_67770922-5e0a"), foe("S_WYR_SkeletalDragon_HitProxy_Head_2d266951"), foe("S_WYR_SkeletonDragon_Minion_01_9bb09a03")];
        let names = |share: f64| spared_on_the_ground(there(), share).len();
        assert_eq!(names(0.9), 2, "his parts are left out, whatever life he has, so no blast is aimed at him");

        assert_eq!(names(0.2), 1, "only his skeletons are struck");
        assert!(spared_on_the_ground(there(), 0.2)[0].name.contains("Minion"));
    }

    #[test]
    fn grym_is_drawn_to_the_anvil_and_off_its_dry_island() {
        let standing = [(0.8, "Karlach".to_string()), (8.0, "Wyll".to_string())];
        assert_eq!(draws(&standing, false).map(String::as_str), Some("Karlach"));
        assert_eq!(draws(&standing, true).map(String::as_str), Some("Wyll"), "through the lava");
        assert_eq!(draws(&standing[..1], true).map(String::as_str), Some("Karlach"), "nobody else is left");
        assert_eq!(draws(&[], true), None);
    }

    #[test]
    fn ansur_falls_first_in_his_sanctum() {
        let sanctum = vec![foe("S_WYR_SkeletonDragon_Minion_001_aa"), foe("S_WYR_SkeletalDragon_67770922-5e0a-40c5-b3f0-67e8eb50493a")];
        assert_eq!(first(&sanctum), vec!["S_WYR_SkeletalDragon_67770922-5e0a-40c5-b3f0-67e8eb50493a".to_string()]);
    }

    #[test]
    fn volo_is_freed_in_the_fight_at_his_cart_only() {
        let mob = [foe("S_LOW_VoloFate_Agitator_e896"), foe("S_LOW_VoloFate_Thug_Melee_01_9f97")];
        assert_eq!(captives(&mob).collect::<Vec<_>>(), vec!["S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa"]);
        assert_eq!(captives(&[foe("S_HAG_Hag_c457d064")]).count(), 0);
    }

    #[test]
    fn cazador_s_other_spawn_are_nobody_s_foes() {
        let none = std::collections::BTreeSet::new();
        assert!(bystander("S_WYR_VampireSpawns_Petra_6fb6e85e-ccd0-42ef-a37d-1e256a433f3b", &none) && bystander("S_LOW_CazadorsPalace_RitualRoom_Spawn_003_52ed", &none));
        assert!(!bystander("S_GLO_Cazador_2f1880e6", &none) && !bystander("S_LOW_CazadorsPalace_RitualRoom_Ghast_01_0692", &none));
    }

    #[test]
    fn the_spawn_that_strike_are_foes_all_of_them() {
        let struck = std::collections::BTreeSet::from(["S_LOW_CazadorsPalace_RitualRoom_Spawn_001_062ff971".to_string()]);
        assert!(!bystander("S_LOW_CazadorsPalace_RitualRoom_Spawn_001_062ff971", &struck) && !bystander("S_LOW_CazadorsPalace_RitualRoom_Spawn_004_a4dc", &struck));
        assert!(bystander("S_WYR_VampireSpawns_Petra_6fb6e85e", &struck));
    }

    #[test]
    fn a_steel_watcher_is_left_to_the_spells_while_its_guards_stand() {
        let bank = vec![foe("S_LOW_CountingHouse_DockWatchers_000_63ec"), foe("S_LOW_CountingHouse_Guard_04_8e3c")];
        assert_eq!(without_bursting(bank.clone(), true).len(), 1, "hand to hand: the guard first");
        assert_eq!(without_bursting(bank.clone(), false).len(), 2, "from afar: either");
        assert_eq!(without_bursting(bank[..1].to_vec(), true).len(), 1, "the last one standing");
    }

    #[test]
    fn the_colony_s_shepherd_and_mistress_fall_before_their_dead_and_lashers() {
        let room = vec![
            foe("S_COL_NecromancerRoom_Zombie_Greater_000_9a41"),
            foe("S_COL_NecromancerRoom_Ghoul_Flying_001_2c0e"),
            foe("S_COL_NecromancerRoom_DeathShepherd_000_1627bff7-5674-45f6-9da5-582521ce9296"),
        ];
        assert_eq!(first(&room), vec!["S_COL_NecromancerRoom_DeathShepherd_000_1627bff7-5674-45f6-9da5-582521ce9296".to_string(), "S_COL_NecromancerRoom_Ghoul_Flying_001_2c0e".to_string()]);
        let barracks = vec![foe("S_COL_Barracks_SkullLasher_002_bc8d35c0"), foe("S_COL_Barracks_MistressOfSouls_6068a46e-bbe4-4fc6-b955-cd8886fa5542")];
        assert_eq!(first(&barracks)[0], "S_COL_Barracks_MistressOfSouls_6068a46e-bbe4-4fc6-b955-cd8886fa5542");
        assert_eq!(first(&barracks).len(), 2);
    }

    #[test]
    fn the_leader_of_a_known_fight_falls_first_and_the_thralls_are_left() {
        let lair = vec![foe("S_HAG_Hag_MaskedVictim1_d283"), foe("S_HAG_Hag_c457d064-83fb"), foe("HAG_Illusion_1")];
        assert_eq!(first(&lair), vec!["S_HAG_Hag_c457d064-83fb".to_string()]);
        assert_eq!(without_spared(lair).len(), 2, "the masked thrall is not struck while others stand");
        let thralls = vec![foe("S_HAG_Hag_MaskedVictim1_d283"), foe("S_HAG_Hag_c457d064-83fb")];
        assert_eq!(without_spared(thralls.clone()).len(), 1);
        let alone = vec![foe("S_HAG_Hag_MaskedVictim1_d283")];
        assert!(first(&alone).is_empty(), "no hag, no plan");
        assert_eq!(without_spared(alone).len(), 1);
        let queen = vec![foe("FOR_PhaseSpider_Spawn_1"), foe("S_FOR_Bottomless_Ettercap_01"), foe("S_FOR_Bottomless_SpiderQueen_e6b2")];
        assert_eq!(first(&queen), vec!["S_FOR_Bottomless_SpiderQueen_e6b2".to_string(), "S_FOR_Bottomless_Ettercap_01".to_string()]);
    }

    #[test]
    fn the_first_acts_single_foes_fall_first_and_the_owlbears_young_are_left() {
        let pit = vec![foe("S_UND_HookHorror_Hunter_000_7086"), foe("S_UND_Bulette_307934b5-6fb5-4fdc-a7ff-433a7ba175b3")];
        assert_eq!(first(&pit), vec!["S_UND_Bulette_307934b5-6fb5-4fdc-a7ff-433a7ba175b3".to_string()]);
        let cove = vec![foe("S_UND_Kuotoa_003_db745e99"), foe("S_UND_KuoToaGod_BOOOAL_abede50d-0d73")];
        assert_eq!(first(&cove), vec!["S_UND_KuoToaGod_BOOOAL_abede50d-0d73".to_string()]);
        let nest = vec![foe("S_FOR_OwlBear_Cub_001_c66b"), foe("S_FOR_OwlBear_e903a41f-8ef7")];
        assert_eq!(first(&nest), vec!["S_FOR_OwlBear_e903a41f-8ef7".to_string()]);
        assert_eq!(without_spared(nest).len(), 1, "the cub is not struck while the owlbear stands");
        let throne = vec![foe("S_GOB_Guard_1"), foe("S_GOB_GoblinKing_11337af0-6a57")];
        assert_eq!(first(&throne), vec!["S_GOB_GoblinKing_11337af0-6a57".to_string()]);
    }
}
