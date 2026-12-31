//! What a skill does, read from the game's own data: how it is rolled, what it hurts, what it lays on whom, how wide it falls, whom it may be aimed at.
//!
//! The fields read are those the game itself goes by (`SpellRoll`, `SpellSuccess`, `SpellProperties`, `TargetConditions` and the like in `Spell_*.txt`), so a skill
//! of any class, race, feat, weapon or worn thing is known without being named here. One the bot can do nothing with says why ([`read`]'s error).

use super::super::odds::sums::{Roll, ABILITIES};
use super::worth::{self, Worth};
use crate::map::stats::Stats;

/// How a skill is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// a blow with the weapon (or the fist) in place of a plain one
    Blow,
    /// a shot with the bow or crossbow in place of a plain one
    Shot,
    /// a run at an enemy with a blow at its end, from so far off at most
    Rush(f64),
    /// a spell aimed at one enemy (some at a few), from so far off at most
    Bolt(f64),
    /// a spell that falls on everybody within so far of the one aimed at
    Ball(f64),
    /// everybody within so far of the one who uses it
    Around(f64),
    /// everybody in a cone from the one who uses it: how long, how many degrees across
    Cone(f64, f64),
    /// everybody on a line from the one who uses it: how long, how wide
    Line(f64, f64),
    /// something that readies or shields the one who uses it
    Ready,
    /// something that readies or shields one of the party, from so far off at most
    Lend(f64),
    /// something that heals one of the party from so far off at most
    Mend(f64),
    /// something that heals all of the party within so far
    MendAll(f64),
    /// somebody or something called up to fight
    Call,
}

/// What a skill asks of the one it is aimed at.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Ask {
    /// it has not this status on
    Without(String),
    /// it has this status on
    With(String),
    /// it is of this sort (a tag of the game's), or it is not
    Sort(String, bool),
    /// it is of one of these sorts
    OneOf(Vec<String>),
    /// it has no more hit points than this
    AtMost(i64),
}

/// A skill as the data tell it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Move {
    /// its name
    pub(super) spell: String,
    /// how it is used
    pub(super) kind: Kind,
    /// what it hurts beyond the weapon, on the average (or heals, or the hit points it lends)
    pub(super) hurt: f64,
    /// how much of a plain blow of the weapon is in it
    pub(super) weapon: f64,
    /// what the statuses it lays are worth: on an enemy the harm, on one of the party the good
    pub(super) laid: f64,
    /// what it gives the one who uses it beside
    pub(super) own: f64,
    /// the first status it lays, for not laying it twice
    pub(super) status: Option<String>,
    /// the game's groups that status is of (`SG_Frightened;SG_Condition`)
    pub(super) groups: String,
    /// what tells whether it lands
    pub(super) roll: Roll,
    /// the kind of its hurt (`Fire`)
    pub(super) sort: String,
    /// the share of its hurt it does where it does not land
    pub(super) spared: f64,
    /// whether its dice are more with its caster's level, as a cantrip's are
    pub(super) grows: bool,
    /// what it asks of the one it is aimed at
    pub(super) asks: Vec<Ask>,
    /// what it asks of the one who uses it
    pub(super) needs: Vec<Ask>,
    /// whether it leaves the party's own whole
    pub(super) choosy: bool,
    /// whether it lies on the ground for turns: nobody of the party is to be near
    pub(super) apart: bool,
    /// whether an evoker's friends are left whole by it
    pub(super) sculpted: bool,
    /// whether it is cast, and no blow or shot of the weapon's
    pub(super) cast: bool,
    /// how many metres of the turn's walk it takes
    pub(super) metres: f64,
}

/// One thing the data have a skill do: `IF(...):ApplyStatus(SELF,BLESS,100,10)`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    /// what is done (`ApplyStatus`)
    pub(super) what: String,
    /// with what (`BLESS`, `100`, `10`)
    pub(super) with: Vec<String>,
    /// on what condition, if any
    pub(super) when: Option<String>,
    /// whether it is done to the one who uses the skill
    pub(super) to_self: bool,
    /// whether it is done to the ground
    pub(super) to_ground: bool,
    /// whether it is only told the game's own fighters, for them to judge the skill by
    pub(super) hint: bool,
}

/// `text` cut at each `at` that stands in no brackets.
pub(super) fn cut(text: &str, at: char) -> Vec<&str> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0i32, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if c == at && depth == 0 => {
                out.push(text[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(text[from..].trim());
    out.into_iter().filter(|part| !part.is_empty()).collect()
}

/// The things `text` (a `SpellSuccess`, a `Boosts`) has done, one after another. (The other hand's are left out.)
pub(super) fn calls(text: &str) -> Vec<Call> {
    let mut out = Vec::new();
    for part in cut(text, ';') {
        let (mut rest, mut when, mut to_ground, mut hint) = (part, None, false, false);
        loop {
            if let Some(after) = rest.strip_prefix("IF(") {
                let mut depth = 1;
                let end = after.char_indices().find(|(_, c)| {
                    depth += i32::from(*c == '(') - i32::from(*c == ')');
                    depth == 0
                });
                let Some((end, _)) = end else { break };
                when = Some(after[..end].to_string());
                rest = after[end + 1..].trim_start_matches(':').trim();
            } else if let Some((lead, after)) = rest.split_once(':').filter(|(lead, _)| lead.chars().all(|c| c.is_ascii_uppercase() || c == '_')) {
                hint |= lead == "AI_ONLY";
                to_ground |= lead == "GROUND";
                rest = after.trim();
            } else {
                break;
            }
        }
        let Some((what, args)) = rest.split_once('(') else { continue };
        if what.contains('[') {
            continue;
        }
        let args = args.trim_end().strip_suffix(')').unwrap_or(args);
        let mut with: Vec<String> = cut(args, ',').into_iter().map(str::to_string).collect();
        let to_self = with.first().is_some_and(|a| a == "SELF");
        if to_self || with.first().is_some_and(|a| a == "TARGET" || a == "SWAP") {
            with.remove(0);
        }
        out.push(Call { what: what.trim().to_string(), with, when, to_self, to_ground, hint });
    }
    out
}

/// What a sum of dice comes to on the average (`2d6+3`, `LevelMapValue(D10Cantrip)`), the weapon's own part left out.
pub(super) fn average(sum: &str) -> f64 {
    let mut total = 0.0;
    for part in cut(sum, '+') {
        if let Some(inner) = part.strip_prefix("max(").or_else(|| part.strip_prefix("foreach(")).and_then(|p| p.strip_suffix(')')) {
            total += cut(inner, ',').into_iter().map(average).fold(0.0, f64::max);
            continue;
        }
        let (part, share) = match part.rsplit_once('/') {
            Some((whole, by)) => (whole.trim().trim_start_matches('(').trim_end_matches(')'), 1.0 / by.trim().parse::<f64>().unwrap_or(1.0).max(1.0)),
            None => (part, 1.0),
        };
        if let Some((one, other)) = part.split_once('*') {
            total += share * average(one) * average(other);
            continue;
        }
        let digits = |text: &str| text.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<f64>().ok();
        let value = if let Some(map) = part.strip_prefix("LevelMapValue(") {
            // (A cantrip's dice: one more at the fifth level, another at the tenth, told by `grows`. Any other map is a die that grows with the level.)
            map.find('D').and_then(|at| digits(&map[at + 1..])).map_or(5.0, |die| (die + 1.0) / 2.0 * if map.contains("Cantrip") { 1.0 } else { 1.5 })
        } else if let Some((many, die)) = part.split_once('d').and_then(|(many, die)| Some((many.trim().parse::<f64>().ok()?, digits(die)?))) {
            many * (die + 1.0) / 2.0
        } else if part.ends_with("Modifier") {
            3.0
        } else if part.ends_with("Level") || part.starts_with("ClassLevel(") {
            5.0
        } else {
            part.parse().unwrap_or(0.0)
        };
        total += value * share;
    }
    total
}

/// How much of a plain blow is in a sum (`MainMeleeWeapon/2` half of one).
fn weapon_in(sum: &str) -> f64 {
    let whole = if sum.contains("ImprovisedWeapon") {
        0.4
    } else if sum.contains("UnarmedDamage") || sum.contains("MartialArts") {
        0.8
    } else if sum.contains("MeleeWeapon") || sum.contains("RangedWeapon") || sum.contains("MainWeapon") {
        1.0
    } else {
        0.0
    };
    if sum.trim_end().ends_with("/2") {
        whole / 2.0
    } else {
        whole
    }
}

/// What `conditions` (a `TargetConditions`) ask that the bot can tell, and whether they ask for what it cannot give (somebody of a kind no enemy is).
fn asked(conditions: &str) -> Vec<Ask> {
    let mut out = Vec::new();
    // (Only what stands at the top is asked for: of what one of several may be, `(A or B)`, the sorts alone. Left out as well, they had Gale bind a priest of Bane to a plane he is of
    // himself: a spell for fiends, fey, elementals and celestials, and the turn was gone, 2026-12-31.)
    for part in cut(&conditions.replace(" and ", "\u{1}"), '\u{1}') {
        if part.contains(" or ") {
            out.extend(sorts(part).map(Ask::OneOf));
            continue;
        }
        let (part, wanted) = part.strip_prefix("not ").map_or((part, true), |rest| (rest.trim(), false));
        if part.starts_with('(') {
            continue;
        }
        let Some((what, args)) = part.split_once('(') else { continue };
        let first = args.split([',', ')']).next().unwrap_or("").trim().trim_matches('\'').to_string();
        match (what.trim(), wanted) {
            ("HasStatus", true) => out.push(Ask::With(first)),
            ("HasStatus", false) => out.push(Ask::Without(first)),
            ("Tagged", _) => out.push(Ask::Sort(first, wanted)),
            ("HasHPMoreThan", false) => out.extend(first.parse().ok().map(Ask::AtMost)),
            _ => {}
        }
    }
    out
}

/// The sorts of a group that names nothing else, `(Tagged('FEY') or Tagged('FIEND'))`.
fn sorts(group: &str) -> Option<Vec<String>> {
    let named = |one: &str| one.trim().strip_prefix("Tagged('").and_then(|rest| rest.strip_suffix("')")).map(str::to_string);
    group.strip_prefix('(')?.strip_suffix(')')?.split(" or ").map(named).collect()
}

/// What tells whether a skill lands, by its `SpellRoll`.
fn rolled(roll: &str) -> Roll {
    if roll.trim().is_empty() {
        return Roll::Sure;
    }
    if let Some(ability) = roll.split("SavingThrow(Ability.").nth(1) {
        return ABILITIES.iter().position(|a| ability.starts_with(a)).map_or(Roll::Unread, Roll::Save);
    }
    let kinds = [("RangedSpellAttack", Roll::Spell), ("MeleeSpellAttack", Roll::Touch), ("RangedWeaponAttack", Roll::Shot), ("MeleeWeaponAttack", Roll::Hand), ("MeleeUnarmedAttack", Roll::Hand)];
    kinds.into_iter().find(|(kind, _)| roll.contains(kind)).map_or(Roll::Unread, |(_, roll)| roll)
}

/// What an enemy standing in a surface loses, by the surface a skill makes: it slips, it is held, it chokes, it is cut.
const SURFACES: [(&str, f64); 8] =
    [("Web", 8.0), ("Vines", 8.0), ("Grease", 7.0), ("SpikeGrowth", 8.0), ("StinkingCloud", 9.0), ("CloudkillCloud", 18.0), ("BlackTentacles", 14.0), ("Overgrowth", 5.0)];
/// Parts of the names of those called up who strike nobody, are called by other means, or are a beam or a trap that would lie at the caller's own feet.
const NO_FIGHTERS: [&str; 13] = [
    "FindFamiliar",
    "ArcaneEye",
    "_Move",
    "IceBlock",
    "InvokeDuplicity",
    "AnimateDead",
    "CreateUndead",
    "SpiritualWeapon",
    "Moonbeam",
    "GlyphOfWarding",
    "HungerOfHadar",
    "SpreadingSpores",
    "ExplodingFlumph",
];

/// Parts of the names of those of them that something worn or held calls up to fight all the same: weapons of the spirit that strike by themselves, a raven that blinds.
const FIGHTERS: [&str; 2] = ["MAG_SpiritualWeapon", "MAG_FindFamiliar_Raven"];
/// The beams called down where an enemy stands, by something held or by a druid, with what each hurts there and how wide it is, in metres. (A druid's stays where it is, and hurts whoever stands in it
/// as its turn begins: half as much again.)
const BEAMS: [(&str, f64, f64); 2] = [("Target_SHA_SelunesBlessing_Moonbeam", 11.0, 2.5), ("Target_Moonbeam", 16.5, 1.0)];

/// How far a skill reaches in metres, where its data say so (the weapon's own reach otherwise).
fn metres(spells: &Stats, name: &str, field: &str) -> Option<f64> {
    spells.field(name, field).and_then(|r| r.trim().parse().ok())
}

/// What the skill `name` does, or why the bot leaves it be.
pub(super) fn read(spells: &Stats, statuses: &Stats, name: &str) -> Result<Move, &'static str> {
    let field = |key: &str| spells.field(name, key).unwrap_or("");
    // (One of the choices may carry the whole list itself: a brand of weakness does, each of its three.)
    if !field("ContainerSpells").trim().is_empty() && !field("ContainerSpells").split(';').any(|choice| choice.trim() == name) {
        return Err("a choice of others, each looked at by itself");
    }
    if !field("RootSpellID").is_empty() && field("RootSpellID") != name {
        return Err("another from a higher slot");
    }
    if field("UseCosts").contains("ReactionActionPoint") {
        return Err("a reaction, which the game takes by itself");
    }
    if ["Throw", "Wall", "Teleportation"].contains(&field("SpellType")) {
        return Err("asks for a thing to throw, a wall's two ends or a place to go to");
    }
    let conditions = field("TargetConditions");
    let done: Vec<Call> = calls(field("SpellSuccess")).into_iter().chain(calls(field("SpellProperties"))).filter(|c| !c.to_ground || ["Summon", "CreateSurface"].contains(&c.what.as_str())).collect();
    // (What a thing called up does, a cloud of daggers, is told only as a hint to the game's own fighters.)
    let summons = done.iter().any(|c| c.what == "Summon");
    let done: Vec<Call> = done.into_iter().filter(|c| !c.hint || summons && c.what == "DealDamage").collect();
    let surface = done.iter().filter(|c| c.what == "CreateSurface").find_map(|c| SURFACES.iter().find(|(name, _)| c.with.iter().any(|w| w == name)));
    let roll = field("SpellRoll");
    let harmful = field("SpellFlags").split(';').any(|f| f.trim() == "IsHarmful") || field("CycleConditions").contains("Enemy()") && !field("CycleConditions").contains("not Enemy()");
    // (Whoever is to throw a saving throw or to be hit is an enemy, whatever else the data leave out.)
    let on_enemies = harmful || !roll.is_empty() || surface.is_some() || done.iter().any(|c| c.what == "DealDamage" && !c.to_self);
    let to_self = conditions.trim() == "Self()" || field("SpellType") == "Shout" && !on_enemies && !conditions.contains("Ally()") && !conditions.contains("not Enemy()");
    let (mut hurt, mut weapon, mut mended) = (0.0, 0.0, 0.0);
    let (mut laid, mut own, mut status) = (Worth::default(), Worth::default(), None);
    // (What is done on a condition of its own counts for half, and the hurt of one of two cases once: the two are one or the other.)
    let mut on_condition = 0.0f64;
    for call in &done {
        let first = call.with.first().map_or("", String::as_str);
        match call.what.as_str() {
            "DealDamage" if !call.to_self => {
                let (more, blow) = (average(first), weapon_in(first));
                if call.when.is_some() {
                    on_condition = on_condition.max(more);
                    weapon = f64::max(weapon, blow);
                } else {
                    (hurt, weapon) = (hurt + more, weapon.max(blow));
                }
            }
            "RegainHitPoints" => mended = f64::max(mended, average(first)),
            "ApplyStatus" | "ApplyEquipmentStatus" => {
                // (One laid on the weapon in hand names the hand first.)
                let at = usize::from(call.what == "ApplyEquipmentStatus");
                let first = call.with.get(at).map_or("", String::as_str);
                let turns = call.with.get(at + 2).and_then(|t| t.parse::<f64>().ok()).unwrap_or(1.0);
                let what = worth::of(statuses, first, turns).times(if call.when.as_ref().is_some_and(|when| when.contains("SavingThrow")) { worth::LANDS } else { 1.0 });
                if call.to_self && !to_self {
                    own = own.with(what);
                } else {
                    if status.is_none() && what != Worth::default() {
                        status = Some(first.to_string());
                    }
                    laid = laid.with(what);
                }
            }
            "Force" if !call.to_self => laid.harm = laid.harm.max(2.0),
            _ => {}
        }
    }
    hurt += on_condition / 2.0;
    if let Some((_, harm)) = surface {
        laid.harm += harm;
    }
    let range = metres(spells, name, "TargetRadius").unwrap_or(1.5);
    let many = |field: &str| metres(spells, name, field).unwrap_or(1.0).max(1.0);
    // (The kind of the first hurt it does, where the skill has none for itself.)
    let sort = done.iter().filter(|c| c.what == "DealDamage").find_map(|c| c.with.get(1)).map_or(field("DamageType"), String::as_str);
    let mut found = Move {
        spell: name.to_string(),
        kind: Kind::Ready,
        hurt: hurt * if field("SpellType") == "Projectile" { many("AmountOfTargets") } else { 1.0 },
        weapon,
        laid: laid.harm,
        own: own.good - own.harm,
        groups: status.as_deref().and_then(|status| statuses.field(status, "StatusGroups")).unwrap_or("").to_string(),
        status,
        roll: rolled(roll),
        sort: sort.to_string(),
        // (What an evoker's cantrip alone does to one who saves is not counted.)
        spared: if calls(field("SpellFail")).iter().any(|c| c.what == "DealDamage" && c.when.is_none()) { 0.5 } else { 0.0 },
        grows: field("SpellSuccess").contains("Cantrip)") || field("AmountOfTargets").contains("LevelMapValue"),
        asks: asked(conditions),
        needs: asked(field("RequirementConditions")),
        apart: surface.is_some(),
        choosy: conditions.contains("not Ally()") || conditions.contains("Enemy()") && !conditions.contains("not Enemy()"),
        sculpted: conditions.contains("SculptSpells"),
        cast: field("SpellFlags").split(';').any(|f| f.trim() == "IsSpell"),
        // (All the way there, by the game's own reckoning ("Movement:Distance"), for what reads as no number: it cost none, 2026-12-29.)
        metres: field("UseCosts").split(';').find_map(|part| part.trim().strip_prefix("Movement:")).map_or(0.0, |m| m.trim().parse().unwrap_or(f64::INFINITY)),
    };
    // (One that comes of a blow is the blow: "Moonlight Butterflies" strikes with the glaive and leaves its swarm beside whom it struck. Called up at an empty spot, it struck
    // nobody, and Karlach's first action was lost in every fight, 2026-12-24.)
    if let Some((_, hurts, wide)) = BEAMS.iter().find(|(beam, ..)| *beam == name) {
        (found.kind, found.hurt, found.roll, found.apart) = (Kind::Ball(*wide), *hurts, Roll::Unread, true);
        return Ok(found);
    }
    if summons && hurt <= 0.0 && weapon <= 0.0 {
        found.kind = Kind::Call;
        let fights = FIGHTERS.iter().any(|part| name.contains(part)) || !NO_FIGHTERS.iter().any(|part| name.contains(part)) && ["Summon", "Damage"].contains(&field("VerbalIntent"));
        return if fights { Ok(found) } else { Err("calls up what does not fight, or what lies where it is called") };
    }
    if mended > 0.0 && !on_enemies {
        found.hurt = mended;
        found.kind = metres(spells, name, "AreaRadius").filter(|_| field("SpellType") == "Shout").map_or(Kind::Mend(if to_self { 0.0 } else { range }), Kind::MendAll);
        return Ok(found);
    }
    if !on_enemies || to_self {
        found.laid = laid.good - laid.harm;
        if found.laid <= worth::LEAST {
            return Err("gives nothing a fight is won by");
        }
        found.kind = if to_self { Kind::Ready } else { Kind::Lend(range) };
        return Ok(found);
    }
    if hurt <= 0.0 && weapon <= 0.0 && laid.harm < worth::LEAST {
        return Err("does an enemy no harm the data tell of");
    }
    let wide = metres(spells, name, "AreaRadius").or(metres(spells, name, "ExplodeRadius")).filter(|r| (1.0..20.0).contains(r));
    found.kind = match field("SpellType") {
        "Rush" => Kind::Rush(metres(spells, name, "TargetRadius").or(metres(spells, name, "Range")).unwrap_or(9.0)),
        "Zone" => {
            let long = metres(spells, name, "Range").unwrap_or(range);
            match (field("Shape"), metres(spells, name, "Angle"), metres(spells, name, "Base")) {
                ("Cone", Some(angle), _) => Kind::Cone(long, angle),
                (_, _, across) => Kind::Line(long, across.unwrap_or(2.0)),
            }
        }
        "Shout" => Kind::Around(wide.unwrap_or(3.0)),
        _ if roll.contains("MeleeWeaponAttack") || roll.contains("MeleeUnarmedAttack") => Kind::Blow,
        _ if roll.contains("RangedWeaponAttack") || weapon > 0.0 && roll.contains("Ranged") => Kind::Shot,
        _ => wide.map_or(Kind::Bolt(range), Kind::Ball),
    };
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_read_with_its_dice_its_maps_and_its_half() {
        assert_eq!(average("3d8"), 13.5);
        assert_eq!(average("(2d8)/2"), 4.5);
        assert_eq!(average("LevelMapValue(D10Cantrip)"), 5.5);
        assert_eq!(average("max(1, 1d8+StrengthModifier)"), 7.5);
        assert_eq!(average("MainMeleeWeapon + LevelMapValue(SuperiorityDie)"), 5.0);
        assert_eq!(average("4*ClassLevel(Paladin)"), 20.0);
        assert_eq!((weapon_in("MainMeleeWeapon"), weapon_in("MainMeleeWeapon/2"), weapon_in("2d6")), (1.0, 0.5, 0.0));
    }

    #[test]
    fn what_is_done_is_told_with_its_condition_and_to_whom() {
        let done = calls("IF(Character() and not SavingThrow(Ability.Dexterity, SourceSpellDC())):ApplyStatus(PRONE,100,1);GROUND:DealDamage(1d4,Fire);ApplyStatus(SELF, SHIELD, 100, -1);AI_ONLY:ApplyStatus(NO,1,1)");
        assert_eq!(done.len(), 4);
        assert!(done[3].hint && !done[2].hint);
        assert!(done[0].what == "ApplyStatus" && done[0].with == ["PRONE", "100", "1"] && done[0].when.is_some() && !done[0].to_self);
        assert!(done[1].to_ground && done[1].with == ["1d4", "Fire"]);
        assert!(done[2].to_self && done[2].with == ["SHIELD", "100", "-1"]);
    }

    #[test]
    fn what_is_asked_of_the_one_aimed_at_is_read() {
        let asks = asked("Character() and not Self() and not HasStatus('SG_Prone') and Tagged('UNDEAD') and not HasHPMoreThan(24) and (Tagged('BEAST') or Tagged('PLANT')) and not (not Player(context.Source) and HasStatus('DAZED'))");
        assert_eq!(asks, [Ask::Without("SG_Prone".into()), Ask::Sort("UNDEAD".into(), true), Ask::AtMost(24), Ask::OneOf(vec!["BEAST".into(), "PLANT".into()])]);
        assert_eq!(asked("not Ally() and (Tagged('FEY') or HasStatus('DAZED'))"), [], "a group of other things is not read");
    }
}
