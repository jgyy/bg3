//! The deadly places of a level (`Triggers/_merged.lsf`): the spaces its story kills in (or sets a walker back from).
//!
//! A level's triggers are spaces the story watches. Those it names `...DeathTrigger...` are the ones a character
//! does not come out of as it went in: the floor of a pit, the air above a chasm, and, in the Gauntlet of Shar's
//! Faith-Leap trial, everything of a hall's floor that is not the unseen path across it (and the air above that
//! floor: nobody jumps there). A trigger is a box (its half `Extents` about its place) or a flat shape (its `Points`
//! about its place, and its `Height` upwards from it), turned as its `RotationQuat` says. The ground inside one is
//! no ground to the map ([`super::grid::Grid::doom`]), and no jump passes through one.
//!
//! The triggers named `Stats_...` bound the areas the game gives a level of their own ([`areas`], [`levels`]): the
//! crash site is of level 1, the Underdark of 4, the Lower City of 10; a few are balls (a `Radius` about their place).

use super::objects::{nodes, Raw};

/// What the story's deadly triggers have in their names, and how far about each, in metres, is still ground by a deadly space.
/// (The pit behind the phase spider queen's lair sets whoever steps in down in the Underdark with no life left: Lae'zel stepped over its brink for a sight of the last spider, and the fight was won
/// for nothing, 2026-12-28. No more than its brink is kept off: the lair lies all round it.)
const DEADLY: [(&str, f64); 2] = [("DeathTrigger", PERIL), ("S_FOR_Bottomless_UnderdarkEntrance", BRINK)];
/// How far about a deadly space's outline and heights one is by it.
pub const PERIL: f64 = 12.0;
/// How far about a pit's one is by it.
const BRINK: f64 = 1.5;
/// What the deadly triggers that kill somebody else have in their names (the priests of the Conquering God die in the
/// owlbear's cave by one: a corridor of it is no place the party dies in).
const NOT_OURS: [&str; 1] = ["PriestsConqueringGod"];
/// What the triggers that bound an area with a level of its own have at the start of their names.
const AREA: &str = "Stats_";
/// What the triggers that bound guarded ground have in their names (`...TrespassArea`, `...TrespassingArea`, `...Trespass_Box`).
const GUARDED: &str = "Trespass";
/// How many corners the outline of a ball has.
const ROUND: u32 = 16;
/// What the triggers have in their names that call up a creature when one of the party steps in (the tentacles on the Netherbrain's
/// back: sixteen rise out of the brain under whoever walks across it, bg3.wiki, The Netherbrain/Combat).
const LURKING: [&str; 1] = ["TentacleSpawnTrigger"];

/// Harmful floors that no trigger of the level tells of, measured by hand: each level, its outline's west, south, east and north ends, and
/// its lowest and highest height. (None now. The crèche's hatchery lake of acid (`SurfaceInvisibleGithAcid`, `CRE_HATCHERY_ACIDPOOL`: 2d6 acid on
/// entering and every turn; bg3.wiki "Crèche Y'llek") was walled off here from 2026-12-18 to 2026-12-19, after Shadowheart lay down in it out of
/// a fight and died, and with it the only way to the keeper, the egg and the ladder up to his cliff: the walks ended 32 m and 39 m short. It is
/// crossed by the objectives that have `braves`, with every member whole, and the harm gate of `travel::harm` to flee it.)
const BY_HAND: [(&str, [f64; 4], f64, f64); 0] = [];

/// The harmful floors of `level` measured by hand ([`BY_HAND`]), as deadly spaces.
pub fn by_hand(level: &str) -> Vec<Zone> {
    BY_HAND.iter().filter(|(l, ..)| *l == level).map(|(_, [w, s, e, n], low, high)| Zone { ground: vec![[*w, *s], [*e, *s], [*e, *n], [*w, *n]], low: *low, high: *high, berth: PERIL }).collect()
}

/// A deadly space of a level.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// its outline on the ground: the corners in order, each east and north in metres
    pub ground: Vec<[f64; 2]>,
    /// its lowest height
    pub low: f64,
    /// its highest height
    pub high: f64,
    /// how far about it is by it, in metres
    pub berth: f64,
}

impl Zone {
    /// Whether a spot of the ground plan lies within the outline.
    pub fn over(&self, x: f64, z: f64) -> bool {
        let mut inside = false;
        for (i, a) in self.ground.iter().enumerate() {
            let b = self.ground[(i + 1) % self.ground.len()];
            if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
        }
        inside
    }

    /// Whether a spot lies within the outline or within `berth` metres to its east, west, north or south.
    pub fn near(&self, x: f64, z: f64, berth: f64) -> bool {
        self.over(x, z) || [(berth, 0.0), (-berth, 0.0), (0.0, berth), (0.0, -berth)].iter().any(|(dx, dz)| self.over(x + dx, z + dz))
    }

    /// The outline's bounds: its least and greatest east, its least and greatest north.
    pub fn bounds(&self) -> [f64; 4] {
        let fold = |k: usize, least: bool| self.ground.iter().map(|p| p[k]).fold(if least { f64::MAX } else { f64::MIN }, |a, b| if least { a.min(b) } else { a.max(b) });
        [fold(0, true), fold(0, false), fold(1, true), fold(1, false)]
    }

    /// The box about it: its bounds east, north and in height, the least and the greatest of each.
    pub fn boxed(&self) -> [f64; 6] {
        let [west, east, south, north] = self.bounds();
        [west, east, south, north, self.low, self.high]
    }
}

/// A vector turned by a quaternion (x, y, z, w).
fn turned(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let (u, w) = ([q[0], q[1], q[2]], q[3]);
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross(u, v).map(|c| 2.0 * c);
    let s = cross(u, t);
    [v[0] + w * t[0] + s[0], v[1] + w * t[1] + s[1], v[2] + w * t[2] + s[2]]
}

/// The spots a level's `Triggers/_merged.lsf` file puts its triggers at, by their GUIDs: where a door that leads
/// elsewhere sets its user down is often one (the game answers for where an item or a character is, not a trigger).
pub fn spots(bytes: &[u8]) -> Result<Vec<(String, [f64; 3])>, String> {
    let all = nodes(bytes, &["MapKey", "Position"])?;
    // (Each node's place: the `Transform` node it holds.)
    let placed: std::collections::HashMap<i32, &super::objects::Raw> = all.iter().filter(|n| n.kind == "Transform").map(|n| (n.parent, n)).collect();
    Ok(all
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == "GameObjects")
        .filter_map(|(i, n)| {
            let guid = n.text("MapKey").filter(|g| g.len() == 36)?;
            let at = placed.get(&(i as i32))?.numbers("Position");
            (at.len() == 3).then(|| (guid, [f64::from(at[0]), f64::from(at[1]), f64::from(at[2])]))
        })
        .collect())
}

/// The space a trigger takes up: the node `i` of `all`, a box, a flat shape or a ball.
fn shape(all: &[Raw], i: usize) -> Option<Zone> {
    let trigger = all.get(i)?;
    let inside = || all.iter().filter(move |n| n.parent == i as i32);
    let placed = inside().find(|n| n.kind == "Transform")?;
    let at: Vec<f64> = placed.numbers("Position").iter().map(|v| f64::from(*v)).collect();
    if at.len() != 3 {
        return None;
    }
    let quat: Vec<f64> = placed.numbers("RotationQuat").iter().map(|v| f64::from(*v)).collect();
    let quat = if quat.len() == 4 { [quat[0], quat[1], quat[2], quat[3]] } else { [0.0, 0.0, 0.0, 1.0] };
    let spot = |x: f64, z: f64| {
        let t = turned(quat, [x, 0.0, z]);
        [at[0] + t[0], at[2] + t[2]]
    };
    let extents = trigger.numbers("Extents");
    let points: Vec<[f64; 2]> = inside().filter(|n| n.kind == "Points").map(|n| n.numbers("Object")).filter(|p| p.len() == 2).map(|p| spot(f64::from(p[0]), f64::from(p[1]))).collect();
    if extents.len() == 3 {
        let (wide, tall, deep) = (f64::from(extents[0]), f64::from(extents[1]), f64::from(extents[2]));
        Some(Zone { ground: vec![spot(-wide, -deep), spot(wide, -deep), spot(wide, deep), spot(-wide, deep)], low: at[1] - tall, high: at[1] + tall, berth: PERIL })
    } else if points.len() >= 3 {
        let height = trigger.numbers("Height").first().map_or(0.0, |h| f64::from(*h));
        Some(Zone { ground: points, low: at[1], high: at[1] + height, berth: PERIL })
    } else {
        // (A ball: its outline a ring of sixteen corners.)
        let radius = trigger.numbers("Radius").first().map(|r| f64::from(*r)).filter(|r| *r > 0.0)?;
        let ring = (0..ROUND).map(|k| std::f64::consts::TAU * f64::from(k) / f64::from(ROUND)).map(|a| [at[0] + radius * a.cos(), at[2] + radius * a.sin()]).collect();
        Some(Zone { ground: ring, low: at[1] - radius, high: at[1] + radius, berth: PERIL })
    }
}

/// How far about the trigger called `name` is by a deadly space (None: it is none, or one for somebody else).
fn berth_of(name: &str) -> Option<f64> {
    DEADLY.iter().find(|(part, _)| name.contains(part) && !name.starts_with("MusicVolume") && !NOT_OURS.iter().any(|w| name.contains(w))).map(|(_, berth)| *berth)
}

/// The deadly spaces of a level's `Triggers/_merged.lsf` file.
pub fn parse(bytes: &[u8]) -> Result<Vec<Zone>, String> {
    let all = nodes(bytes, &["Name", "Position", "RotationQuat", "Object", "Height", "Extents"])?;
    Ok(all
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.kind == "GameObjects")
        .filter_map(|(i, trigger)| Some((i, berth_of(&trigger.text("Name")?)?)))
        .filter_map(|(i, berth)| shape(&all, i).map(|zone| Zone { berth, ..zone }))
        .collect())
}

/// Where a level's `Triggers/_merged.lsf` file has creatures lie in wait (see [`LURKING`]): each trigger's place and how far about
/// it the trigger reaches on the ground (a ball's radius, a box's greater half side).
pub fn lurking(bytes: &[u8]) -> Result<Vec<([f64; 3], f64)>, String> {
    let all = nodes(bytes, &["Name", "Position", "Extents", "Radius"])?;
    let placed: std::collections::HashMap<i32, &Raw> = all.iter().filter(|n| n.kind == "Transform").map(|n| (n.parent, n)).collect();
    Ok(all
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.kind == "GameObjects" && trigger.text("Name").is_some_and(|n| LURKING.iter().any(|w| n.contains(w))))
        .filter_map(|(i, trigger)| {
            let at = placed.get(&(i as i32))?.numbers("Position");
            let extents = trigger.numbers("Extents");
            let reach = match trigger.numbers("Radius").first() {
                Some(r) if *r > 0.0 => f64::from(*r),
                _ if extents.len() == 3 => f64::from(extents[0].max(extents[2])),
                _ => return None,
            };
            (at.len() == 3).then(|| ([f64::from(at[0]), f64::from(at[1]), f64::from(at[2])], reach))
        })
        .collect())
}

/// The guarded ground of a level's `Triggers/_merged.lsf` file, where the story watches for trespassers: each trigger's name, and the space it bounds.
pub fn guarded(bytes: &[u8]) -> Result<Vec<(String, Zone)>, String> {
    let all = nodes(bytes, &["Name", "Position", "RotationQuat", "Object", "Height", "Extents"])?;
    Ok(all
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.kind == "GameObjects")
        .filter_map(|(i, trigger)| {
            let name = trigger.text("Name").filter(|n| n.contains(GUARDED))?;
            let zone = shape(&all, i)?;
            let [west, east, ..] = zone.bounds();
            (west.is_finite() && east.is_finite() && west < east).then(|| (name.to_string(), zone))
        })
        .collect())
}

/// A part of a level the game gives a level of its own, as the trigger that bounds it (`Stats_...`): what its creatures
/// and its quests' steps are worth is that level's (`Public/*/Levelmaps/AreaLevelOverrides.lsx`, which the trigger names
/// an entry of).
#[derive(Debug, Clone, PartialEq)]
pub struct Bounds {
    /// the trigger's name without its `Stats_` (`WYR_Farm`)
    pub name: String,
    /// the UUID of the entry of the game's table it belongs to (several triggers may share one: Wyrm's Crossing's farm,
    /// cellars and tunnels)
    pub of: String,
    /// the space it takes up
    pub zone: Zone,
}

/// A UUID as its text, from the sixteen bytes a file keeps it in (the first three groups little-endian, the rest in
/// pairs turned round).
fn uuid(bytes: &[u8]) -> Option<String> {
    let b: &[u8; 16] = bytes.first_chunk()?;
    let order = [3, 2, 1, 0, 5, 4, 7, 6, 9, 8, 11, 10, 13, 12, 15, 14];
    let hex: Vec<String> = order.iter().map(|&i| format!("{:02x}", b[i])).collect();
    Some(format!("{}-{}-{}-{}-{}", hex[..4].concat(), hex[4..6].concat(), hex[6..8].concat(), hex[8..10].concat(), hex[10..].concat()))
}

/// The areas with a level of their own that a level's `Triggers/_merged.lsf` file bounds.
pub fn areas(bytes: &[u8]) -> Result<Vec<Bounds>, String> {
    let all = nodes(bytes, &["Name", "Position", "RotationQuat", "Object", "Height", "Extents", "Radius", "AreaLevelOverrideGuid"])?;
    Ok(all
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.kind == "GameObjects")
        .filter_map(|(i, trigger)| {
            let name = trigger.text("Name")?.strip_prefix(AREA)?.to_string();
            let mut zone = shape(&all, i)?;
            // (A flat shape's height counts both ways for an area: the Sunlit Wetlands' ground lies under its shape's place,
            // the Risen Road's above its own; read upwards only, the wetlands held no ground at all.)
            if trigger.numbers("Extents").len() != 3 {
                zone.low -= trigger.numbers("Height").first().map_or(0.0, |h| f64::from(*h));
            }
            Some(Bounds { name, of: trigger.value("AreaLevelOverrideGuid").and_then(uuid)?, zone })
        })
        .collect())
}

/// An entry of the game's table of area levels (`AreaLevelOverrides.lsx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// its name without its `Stats_` (`UND_KethericCity`)
    pub name: String,
    /// its UUID
    pub uuid: String,
    /// the level it gives its creatures and its quests' steps
    pub level: i64,
    /// the UUID of the entry it is a part of (all zeros for none)
    pub parent: String,
}

/// The entries of an `AreaLevelOverrides.lsx` file (plain XML: one attribute a line, an entry's UUID its last).
pub fn levels(lsx: &str) -> Vec<Entry> {
    let value = |line: &str, id: &str| line.contains(&format!("id=\"{id}\"")).then(|| line.split("value=\"").nth(1).and_then(|v| v.split('"').next()).unwrap_or("").to_string());
    let (mut name, mut level, mut parent) = (String::new(), 0, String::new());
    let mut found = Vec::new();
    for line in lsx.lines() {
        if let Some(v) = value(line, "EntityLevel") {
            level = v.parse().unwrap_or(0);
        } else if let Some(v) = value(line, "Name") {
            name = v.replace("&apos;", "'").strip_prefix(AREA).unwrap_or(&v).to_string();
        } else if let Some(v) = value(line, "ParentUUID") {
            parent = v;
        } else if let Some(uuid) = value(line, "UUID") {
            found.push(Entry { name: std::mem::take(&mut name), uuid, level, parent: std::mem::take(&mut parent) });
        }
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A square zone of `half` metres about (`x`, `z`), from `low` to `high`.
    pub(crate) fn square(x: f64, z: f64, half: f64, low: f64, high: f64) -> Zone {
        Zone { ground: vec![[x - half, z - half], [x + half, z - half], [x + half, z + half], [x - half, z + half]], low, high, berth: PERIL }
    }

    /// A trigger for a test file: its name, its place, and either a box's half extents or a flat shape's points and
    /// height.
    type Trigger<'a> = (&'a str, [f32; 3], Option<[f32; 3]>, &'a [[f32; 2]], f32);

    /// An LSF file (the layout without sibling links) of triggers.
    fn file(triggers: &[Trigger]) -> Vec<u8> {
        let words = ["Templates", "GameObjects", "Name", "Transform", "Position", "Points", "Object", "Height", "Extents", "RotationQuat", "MapKey"];
        let mut table = 1u32.to_le_bytes().to_vec();
        table.extend((words.len() as u16).to_le_bytes());
        for w in words {
            table.extend((w.len() as u16).to_le_bytes());
            table.extend(w.as_bytes());
        }
        let (mut nodes, mut attributes, mut values) = (Vec::<u8>::new(), Vec::<u8>::new(), Vec::<u8>::new());
        let mut count = 0i32;
        let mut node = |nodes: &mut Vec<u8>, name: u32, parent: i32| {
            nodes.extend(name.to_le_bytes());
            nodes.extend((-1i32).to_le_bytes());
            nodes.extend(parent.to_le_bytes());
            count += 1;
            count - 1
        };
        let mut attribute = |node: i32, key: u32, kind: u32, value: Vec<u8>| {
            attributes.extend(key.to_le_bytes());
            attributes.extend((kind | (value.len() as u32) << 6).to_le_bytes());
            attributes.extend(node.to_le_bytes());
            values.extend(value);
        };
        let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
        node(&mut nodes, 0, -1);
        for (name, at, extents, points, height) in triggers {
            let trigger = node(&mut nodes, 1, 0);
            attribute(trigger, 2, 23, [name.as_bytes(), &[0]].concat());
            attribute(trigger, 10, 23, [name.as_bytes(), &[0]].concat());
            match extents {
                Some(e) => attribute(trigger, 8, 12, floats(e)),
                None => attribute(trigger, 7, 6, floats(&[*height])),
            }
            for p in *points {
                let point = node(&mut nodes, 5, trigger);
                attribute(point, 6, 11, floats(p));
            }
            let placed = node(&mut nodes, 3, trigger);
            attribute(placed, 4, 12, floats(at));
            attribute(placed, 9, 13, floats(&[0.0, 0.0, 0.0, 1.0]));
        }
        let mut out = b"LSOF".to_vec();
        out.extend(7u32.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        for section in [&table, &Vec::new(), &nodes, &attributes, &values] {
            out.extend((section.len() as u32).to_le_bytes());
            out.extend(0u32.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        out.extend(2u32.to_le_bytes());
        for section in [&table, &nodes, &attributes, &values] {
            out.extend(section.iter());
        }
        out
    }

    #[test]
    fn the_deadly_triggers_are_read_as_boxes_and_flat_shapes() {
        let shape: &[[f32; 2]] = &[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 2.0], [2.0, 4.0], [0.0, 4.0]];
        let zones = parse(&file(&[
            ("S_SHA_DeathTrigger_000", [10.0, -30.0, 20.0], Some([2.0, 3.0, 4.0]), &[], 0.0),
            ("S_SHA_DeathTrigger_FirstPart_000", [100.0, -29.0, 200.0], None, shape, 1.25),
            ("S_SHA_SomeOtherTrigger", [0.0, 0.0, 0.0], Some([50.0, 50.0, 50.0]), &[], 0.0),
            ("S_FOR_Owlbear_PriestsConqueringGod_DeathTrigger", [-340.0, 0.0, -107.0], Some([10.0, 5.0, 10.0]), &[], 0.0),
            ("MusicVolumeTrigger_S_FOR_Bottomless_UnderdarkEntrance", [-559.0, -37.0, -365.0], Some([10.0, 5.0, 10.0]), &[], 0.0),
        ]))
        .unwrap();
        let pit = parse(&file(&[("S_FOR_Bottomless_UnderdarkEntrance", [-562.6, -22.3, -359.6], Some([19.25, 3.85, 9.5]), &[], 0.0)])).unwrap();
        assert!(matches!(&pit[..], [z] if z.berth < zones[0].berth && z.high > -19.0), "the pit of the spiders' depths is one, with no more than its brink about it");
        assert_eq!(zones.len(), 2, "only the deadly ones, and not the one that kills priests");
        // The box: its half extents about its place.
        assert_eq!((zones[0].low, zones[0].high), (-33.0, -27.0));
        assert_eq!(zones[0].bounds(), [8.0, 12.0, 16.0, 24.0]);
        assert!(zones[0].over(11.9, 23.9) && !zones[0].over(12.1, 20.0));
        // The flat shape: its points about its place, its height upwards from it.
        assert_eq!((zones[1].low, zones[1].high), (-29.0, -27.75));
        assert!(zones[1].over(101.0, 203.0) && zones[1].over(103.0, 201.0));
        assert!(!zones[1].over(103.0, 203.0), "the corner the shape leaves out");
        assert!(zones[1].near(103.0, 202.5, 1.0) && !zones[1].near(103.5, 203.5, 1.0));
        assert!(parse(b"LSOFxxxx").is_err());
    }

    #[test]
    fn the_spots_of_the_triggers_are_found_by_their_guids() {
        // (A door's target is a trigger: the game answers for the position of items and characters, the file for it.)
        let guid = "4c88fdf5-aa5f-47ea-a315-7129fdd14cc5";
        let spots = spots(&file(&[(guid, [-286.5, 1.25, -136.75], Some([1.0, 1.0, 1.0]), &[], 0.0), ("S_NotAGuid", [1.0, 2.0, 3.0], Some([1.0, 1.0, 1.0]), &[], 0.0)])).unwrap();
        assert_eq!(spots, vec![(guid.to_string(), [-286.5, 1.25, -136.75])], "the one named by a guid");
        assert!(super::spots(b"LSOFxxxx").is_err());
    }

    #[test]
    fn a_quaternion_turns_a_vector() {
        // A quarter turn about the height's axis takes east to south (the game's north is its third axis).
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let t = turned([0.0, half, 0.0, half], [1.0, 0.0, 0.0]);
        assert!(t[0].abs() < 1e-9 && (t[2] + 1.0).abs() < 1e-9, "{t:?}");
        assert_eq!(turned([0.0, 0.0, 0.0, 1.0], [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }
}
