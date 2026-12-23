//! Which spells a level offers: the level-up screen tells of each only its level and its school, in the order of their names. What the class can learn is known
//! (from the game's own lists of spells), so the names are found by laying what is offered along it. (Told by its school alone, the first Evocation of the third
//! level was taken for the Dark Urge: Daylight, two places before Fireball, 2026-12-23; and Darkness a level before, for Shatter.)

/// What each class that learns its spells can learn, by the spells' level: their names' letters in the order the screen shows them, each with its school (its first
/// letter, Evocation's being `V`). From the game's data (`Lists/SpellLists`: "Sorcerer SLevel 6", "Wizard SLevel 6", "Warlock Fiend SLevel 5"; Shadow Blade was seen on offer).
const LISTS: [(&str, i64, &str); 17] = [
    ("Sorcerer", 1, "burninghands:V charmperson:E chromaticorb:V colourspray:I disguiseself:I enhanceleap:T expeditiousretreat:T falselife:N featherfall:T fogcloud:C iceknife:C magearmour:A magicmissile:V rayofsickness:N shield:A sleep:E thunderwave:V witchbolt:V"),
    ("Sorcerer", 2, "blindness:N blur:I cloudofdaggers:C crownofmadness:E darkness:V darkvision:T detectthoughts:D enhanceability:T enlargereduce:T gustofwind:V holdperson:E invisibility:I knock:T mirrorimage:I mistystep:C phantasmalforce:I scorchingray:V seeinvisibility:D shadowblade:I shatter:V web:C"),
    ("Sorcerer", 3, "blink:T counterspell:A daylight:V fear:I fireball:V gaseousform:T grantflight:T haste:T hypnoticpattern:I lightningbolt:V protectionfromenergy:A sleetstorm:C slow:T stinkingcloud:C"),
    ("Sorcerer", 4, "banishment:A blight:N confusion:E dimensiondoor:C dominatebeast:E greaterinvisibility:I icestorm:V polymorph:T stoneskin:A walloffire:V"),
    ("Sorcerer", 5, "cloudkill:C coneofcold:V dominateperson:E holdmonster:E insectplague:C seeming:I telekinesis:T wallofstone:V"),
    ("Sorcerer", 6, "arcanegate:C chainlightning:V circleofdeath:N disintegrate:T eyebite:N globeofinvulnerability:A sunbeam:V"),
    ("Wizard", 1, "burninghands:V charmperson:E chromaticorb:V colourspray:I disguiseself:I enhanceleap:T expeditiousretreat:T falselife:N featherfall:T findfamiliar:C fogcloud:C grease:C iceknife:C longstrider:T magearmour:A magicmissile:V protectionfromevilandgood:A rayofsickness:N shield:A sleep:E tashashideouslaughter:E thunderwave:V witchbolt:V"),
    ("Wizard", 2, "arcanelock:A blindness:N blur:I cloudofdaggers:C crownofmadness:E darkness:V darkvision:T detectthoughts:D enlargereduce:T flamingsphere:C gustofwind:V holdperson:E invisibility:I knock:T magicweapon:T melfsacidarrow:V mirrorimage:I mistystep:C phantasmalforce:I rayofenfeeblement:N scorchingray:V seeinvisibility:D shadowblade:I shatter:V web:C"),
    ("Wizard", 3, "animatedead:N bestowcurse:N blink:T counterspell:A fear:I feigndeath:N fireball:V gaseousform:T glyphofwarding:A grantflight:T haste:T hypnoticpattern:I lightningbolt:V protectionfromenergy:A removecurse:A sleetstorm:C slow:T stinkingcloud:C vampirictouch:N"),
    ("Wizard", 4, "banishment:A blight:N confusion:E conjureminorelemental:C dimensiondoor:C evardsblacktentacles:C fireshield:V greaterinvisibility:I icestorm:V otilukesresilientsphere:V phantasmalkiller:I polymorph:T stoneskin:A walloffire:V"),
    ("Wizard", 5, "cloudkill:C coneofcold:V conjureelemental:C dominateperson:E holdmonster:E planarbinding:A seeming:I telekinesis:T wallofstone:V"),
    ("Wizard", 6, "arcanegate:C chainlightning:V circleofdeath:N createundead:N disintegrate:T eyebite:N fleshtostone:T globeofinvulnerability:A otilukesfreezingsphere:V ottosirresistibledance:E sunbeam:V wallofice:V"),
    ("Warlock", 1, "armourofagathys:A armsofhadar:C burninghands:V charmperson:E command:E expeditiousretreat:T hellishrebuke:V hex:E protectionfromevilandgood:A witchbolt:V"),
    ("Warlock", 2, "blindness:N cloudofdaggers:C crownofmadness:E darkness:V enthrall:E holdperson:E invisibility:I mirrorimage:I mistystep:C rayofenfeeblement:N scorchingray:V shadowblade:I shatter:V"),
    ("Warlock", 3, "counterspell:A fear:I fireball:V gaseousform:T grantflight:T hungerofhadar:C hypnoticpattern:I removecurse:A stinkingcloud:C vampirictouch:N"),
    ("Warlock", 4, "banishment:A blight:N dimensiondoor:C fireshield:V walloffire:V"),
    ("Warlock", 5, "coneofcold:V flamestrike:V holdmonster:E"),
];

/// The letter `LISTS` has for `school`.
fn letter(school: &str) -> &str {
    match school {
        "Evocation" => "V",
        _ => school.get(..1).unwrap_or("?"),
    }
}

/// The name of each of the spells `offered` to a `class` (their levels and schools, as the screen shows them in order), where it is told for sure: None where more than one
/// spell of the class may stand at its place, or the class' list is not known.
pub(super) fn names(class: &str, offered: &[(i64, String)]) -> Vec<Option<&'static str>> {
    let mut told = vec![None; offered.len()];
    for (_, level, list) in LISTS.iter().filter(|(of, ..)| *of == class) {
        let places: Vec<usize> = (0..offered.len()).filter(|i| offered[*i].0 == *level).collect();
        let schools: Vec<&str> = places.iter().map(|i| letter(&offered[*i].1)).collect();
        let spells: Vec<(&'static str, &'static str)> = list.split(' ').filter_map(|spell| spell.split_once(':')).collect();
        for (place, name) in places.into_iter().zip(laid(&schools, &spells)) {
            told[place] = name;
        }
    }
    told
}

/// The spell of `spells` (names and schools) at each place of `schools`, which has them in the same order but for those left out (known already): where only one can be meant.
fn laid(schools: &[&str], spells: &[(&'static str, &'static str)]) -> Vec<Option<&'static str>> {
    // (The first and the last spell each place can have, all the places before it, or after it, having theirs.)
    let mut first = Vec::new();
    let mut next = 0;
    for school in schools {
        let Some(at) = (next..spells.len()).find(|k| spells[*k].1 == *school) else { return vec![None; schools.len()] };
        first.push(at);
        next = at + 1;
    }
    let mut last = Vec::new();
    let mut end = spells.len();
    for school in schools.iter().rev() {
        let Some(at) = (0..end).rev().find(|k| spells[*k].1 == *school) else { return vec![None; schools.len()] };
        last.push(at);
        end = at;
    }
    last.reverse();
    let one = |place: usize| {
        let mut may = (first[place]..=last[place]).filter(|k| spells[*k].1 == schools[place]);
        may.next().filter(|_| may.next().is_none()).map(|k| spells[k].0)
    };
    (0..schools.len()).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a level offers, told by the letters of the schools.
    fn offer(level: i64, letters: &str) -> Vec<(i64, String)> {
        let school = |c: char| match c {
            'V' => "Evocation",
            'A' => "Abjuration",
            'T' => "Transmutation",
            'I' => "Illusion",
            'C' => "Conjuration",
            'E' => "Enchantment",
            'N' => "Necromancy",
            _ => "Divination",
        };
        letters.chars().map(|c| (level, school(c).to_string())).collect()
    }

    #[test]
    fn the_dark_urge_s_fifth_level_offers_fireball_after_daylight() {
        // (As the screen had them, 2026-12-23: the third level's, the second's with Darkness and Scorching Ray known.)
        let mut offered = offer(3, "TAVIVTTTIVACTC");
        offered.extend(offer(2, "NICETDTTVEITICIDIVC"));
        let told = names("Sorcerer", &offered);
        assert_eq!(told[2], Some("daylight"));
        assert_eq!(told[4], Some("fireball"));
        assert_eq!(told[9], Some("lightningbolt"));
        assert_eq!(told[14 + 17], Some("shatter"));
        // (Daylight known: Fireball still told from it.)
        assert_eq!(names("Sorcerer", &offer(3, "TAIVTTTIVACTC"))[3], Some("fireball"));
    }

    #[test]
    fn what_may_be_two_spells_is_told_by_no_name() {
        assert_eq!(names("Sorcerer", &offer(3, "V")), [None]);
        assert_eq!(names("Cleric", &offer(3, "V")), [None]);
        assert_eq!(names("Sorcerer", &offer(3, "DDD")), [None, None, None]);
    }

    #[test]
    fn every_spell_of_the_lists_has_a_name_and_a_school() {
        for (class, level, list) in LISTS {
            assert!(list.split(' ').all(|s| s.split_once(':').is_some_and(|(name, school)| !name.is_empty() && "VATICEND".contains(school))), "{class} {level}");
        }
    }
}
