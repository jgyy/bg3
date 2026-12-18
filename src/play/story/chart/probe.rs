//! PROBE (temporary): the ways between what the line's objectives name, found on the game's own files with every door open.

use std::collections::HashMap;

use super::ladders::{other_end, CLIMBS, GATES, LEAPS};
use crate::bridge::osi::{flat_distance, Pos};
use crate::map::route::{route_for, Avoid, Leg, Link, LEAP};
use crate::map::{objects, pak, zones};
use crate::play::story::walkthrough::{Done, Goal, MAIN_LINE};

/// Where the files put everything of `folders`: by GUID.
fn placed(paks: &[pak::Pak], folders: &[&str]) -> HashMap<String, (String, Pos)> {
    let mut known = HashMap::new();
    for pak in paks {
        for entry in pak.entries.iter().filter(|e| e.name.ends_with("/_merged.lsf") && (e.name.contains("/Levels/") || e.name.contains("/Globals/"))) {
            let parts: Vec<&str> = entry.name.split('/').collect();
            if parts.len() < 6 || !folders.contains(&parts[3]) || !["Items", "Characters", "Triggers"].contains(&parts[4]) {
                continue;
            }
            let Ok(bytes) = pak.read(entry) else { continue };
            let spots: HashMap<String, [f64; 3]> = zones::spots(&bytes).unwrap_or_default().into_iter().collect();
            for o in objects::parse(&bytes).unwrap_or_default() {
                if let Some(at) = spots.get(&o.guid) {
                    known.insert(o.guid.clone(), (o.name.clone(), *at));
                }
            }
        }
    }
    known
}

/// The GUID at the end of a story name.
fn guid(name: &str) -> &str {
    &name[name.len().saturating_sub(36)..]
}

/// What the objective walks to.
fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        Goal::Use(t) | Goal::UseOnce(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) | Goal::TryEach(t) | Goal::Ride(t, _) | Goal::Socket(t, ..) | Goal::Camp(t) => Some(t),
        Goal::UseEach(items) => items.first().copied(),
        _ => None,
    }
}

#[test]
#[ignore]
fn probe_the_ways_of_the_line() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let levels: Vec<String> = std::env::var("PROBE_LEVELS").unwrap_or_else(|_| "INT_Main_A,BGO_Main_A,CTY_Main_A,END_Main".to_string()).split(',').map(str::to_string).collect();
    let leap: f64 = std::env::var("PROBE_LEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(4.5);
    for level in &levels {
        let map = match crate::map::load(&dir, level) {
            Ok(m) => m,
            Err(e) => {
                println!("== {level}: no map ({e})");
                continue;
            }
        };
        let folders: Vec<&str> = std::iter::once(level.as_str()).chain(objects::parts_of(level).iter().copied()).collect();
        let known = placed(&paks, &folders);
        let at = |id: &str| known.get(guid(id)).map(|(_, p)| *p).or_else(|| map.spots.get(guid(id)).copied());
        let mut links: Vec<Link> = Vec::new();
        let (mut ladders, mut lost, mut doors, mut nowhere) = (0, 0, 0, Vec::new());
        for o in &map.objects {
            let id = o.id();
            match &o.teleport {
                Some(to) => match (at(&id), at(to)) {
                    (Some(low), Some(high)) => {
                        doors += 1;
                        links.push(Link { item: id, low, high, one_way: true });
                    }
                    (here, _) => nowhere.push(format!("{id} at {here:?} -> {to}")),
                },
                None if o.name.to_ascii_lowercase().contains("ladder") => match at(&id).and_then(|p| other_end(&map.grid, p, &id).map(|far| (p, far))) {
                    Some((low, high)) => {
                        ladders += 1;
                        links.push(Link { item: id, low, high, one_way: false });
                    }
                    None => lost += 1,
                },
                None => {}
            }
        }
        links.extend(CLIMBS.iter().filter(|c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2, one_way: false }));
        links.extend(LEAPS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
        links.extend(GATES.iter().filter(|g| g.0 == level).map(|g| Link { item: g.1.to_string(), low: g.2, high: g.3, one_way: false }));
        println!("== {level}: {} m2 of ground, {ladders} ladders ({lost} with no far end), {doors} doors that lead elsewhere ({} lead where the files do not say)", map.grid.len() / 4, nowhere.len());
        if std::env::var("PROBE_NOWHERE").is_ok() {
            for n in &nowhere {
                println!("     nowhere: {n}");
            }
        }
        if std::env::var("PROBE_GAPS").is_ok() {
            let began = std::time::Instant::now();
            let gaps = super::bridges::gaps(&map.grid);
            let wide = gaps.iter().filter(|l| crate::bridge::osi::flat_distance(l.low, l.high) > 8.0).count();
            println!("     {} gaps ({wide} wider than 8 m) found in {:?}", gaps.len(), began.elapsed());
            if std::env::var("PROBE_GAPS").is_ok_and(|v| v == "link") {
                links.extend(gaps);
            }
        }
        if let Ok(area) = std::env::var("PROBE_LINKS") {
            // x0,x1,z0,z1: the links with an end in the box
            let v: Vec<f64> = area.split(',').filter_map(|x| x.parse().ok()).collect();
            if v.len() == 4 {
                let inside = |p: &Pos| p[0] >= v[0] && p[0] <= v[1] && p[2] >= v[2] && p[2] <= v[3];
                for l in links.iter().filter(|l| inside(&l.low) || inside(&l.high)) {
                    println!("     link {} [{:.1}, {:.1}, {:.1}] -> [{:.1}, {:.1}, {:.1}] one way: {}", l.item, l.low[0], l.low[1], l.low[2], l.high[0], l.high[1], l.high[2], l.one_way);
                }
            }
        }
        if let Ok(strip) = std::env::var("PROBE_STRIP") {
            // x,z0,z1: the floors along a line north
            let v: Vec<f64> = strip.split(',').filter_map(|x| x.parse().ok()).collect();
            if v.len() == 3 {
                let mut z = v[1];
                while z <= v[2] {
                    let (e, n) = crate::map::grid::place_of(v[0], z);
                    println!("     strip x {} z {z}: floors {:?}", v[0], map.grid.floors(e, n));
                    z += 1.0;
                }
            }
        }
        if let Ok(way) = std::env::var("PROBE_WAY") {
            // a;b with each end x,y,z or an object's GUID: the way between the two
            let ends: Vec<Option<Pos>> = way
                .split(';')
                .map(|e| {
                    let v: Vec<f64> = e.split(',').filter_map(|x| x.parse().ok()).collect();
                    if v.len() == 3 {
                        Some([v[0], v[1], v[2]])
                    } else {
                        at(e)
                    }
                })
                .collect();
            println!("     ends: {ends:?}");
            if let [Some(a), Some(b)] = ends[..] {
                match route_for(&map.grid, a, b, &links, Avoid::default(), leap) {
                    None => println!("     way: no ground under the start"),
                    Some(route) => {
                        println!("     way: {:.0} m short, {} legs", route.short, route.legs.len());
                        let mut last: Option<Pos> = None;
                        for leg in &route.legs {
                            match leg {
                                Leg::Walk(p) => {
                                    if last.is_none_or(|l| crate::bridge::osi::flat_distance(l, *p) > 15.0) {
                                        println!("       walk [{:.0}, {:.0}, {:.0}]", p[0], p[1], p[2]);
                                        last = Some(*p);
                                    }
                                }
                                Leg::Use(item, p) => println!("       use {item} -> [{:.0}, {:.0}, {:.0}]", p[0], p[1], p[2]),
                                Leg::Jump(p) => println!("       jump -> [{:.0}, {:.0}, {:.0}]", p[0], p[1], p[2]),
                            }
                        }
                    }
                }
            }
        }
        let mut from: Option<(String, Pos)> = std::env::var("PROBE_START").ok().and_then(|s| {
            let v: Vec<f64> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3).then(|| ("the start given".to_string(), [v[0], v[1], v[2]]))
        });
        for o in MAIN_LINE.iter().filter(|o| o.level == level) {
            let Some(t) = target(&o.goal) else { continue };
            let Some(to) = at(t) else {
                println!("   -- {}: {t} is not of this level's files (met where the story puts it)", o.name);
                continue;
            };
            if let Some((name, start)) = &from {
                match route_for(&map.grid, *start, to, &links, Avoid::default(), leap) {
                    None => println!("   !! {}: no ground under {name} at {start:?}", o.name),
                    Some(route) => {
                        let mut here = *start;
                        let (mut length, mut jumps, mut used) = (0.0, 0, Vec::new());
                        for leg in &route.legs {
                            let next = match leg {
                                Leg::Walk(p) => *p,
                                Leg::Use(item, p) => {
                                    used.push(if item.is_empty() { "a climb".to_string() } else { item[..item.len().saturating_sub(37)].to_string() });
                                    *p
                                }
                                Leg::Jump(p) => {
                                    jumps += 1;
                                    *p
                                }
                            };
                            length += ((next[0] - here[0]).powi(2) + (next[2] - here[2]).powi(2)).sqrt();
                            here = next;
                        }
                        let mark = if route.short > 6.0 { "!! SHORT" } else { "ok" };
                        println!(
                            "   {mark} {}: {:.0} m short after {length:.0} m, {jumps} jumps, by {used:?} (to {t} at [{:.0}, {:.0}, {:.0}]; the way ends at [{:.1}, {:.1}, {:.1}])",
                            o.name, route.short, to[0], to[1], to[2], here[0], here[1], here[2]
                        );
                    }
                }
            } else {
                println!("   .. {}: starts at {t} [{:.0}, {:.0}, {:.0}]", o.name, to[0], to[1], to[2]);
            }
            // (An objective that leaves the level starts the next level's walk elsewhere: begin afresh.)
            from = if matches!(o.done, Done::LeftLevel(_)) { None } else { Some((o.name.to_string(), to)) };
        }
    }
}

/// PROBE: whether the map's way leads from PROBE_FROM (a GUID or x,y,z) to the ground of each area of PROBE_LAND.
#[test]
#[ignore]
fn probe_the_ways_into_the_areas() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "CTY_Main_A".to_string());
    let leap: f64 = std::env::var("PROBE_LEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(4.5);
    let map = crate::map::load(&dir, &level).expect("a map");
    let folders: Vec<&str> = std::iter::once(level.as_str()).chain(objects::parts_of(&level).iter().copied()).collect();
    let known = placed(&paks, &folders);
    let at = |id: &str| known.get(guid(id)).map(|(_, p)| *p).or_else(|| map.spots.get(guid(id)).copied());
    let mut links: Vec<Link> = Vec::new();
    let mut nowhere = Vec::new();
    let mut locks: HashMap<String, String> = HashMap::new();
    for o in &map.objects {
        let id = o.id();
        if let Some(k) = &o.key {
            locks.insert(id.clone(), k.clone());
        }
        match &o.teleport {
            Some(to) => match (at(&id), at(to)) {
                (Some(low), Some(high)) => links.push(Link { item: id, low, high, one_way: true }),
                (here, _) => nowhere.push(format!("{id} at {here:?} -> {to}")),
            },
            None if o.name.to_ascii_lowercase().contains("ladder") => {
                if let Some((low, high)) = at(&id).and_then(|p| other_end(&map.grid, p, &id).map(|far| (p, far))) {
                    links.push(Link { item: id, low, high, one_way: false });
                }
            }
            None => {}
        }
    }
    links.extend(CLIMBS.iter().filter(|c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2, one_way: false }));
    links.extend(LEAPS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
    links.extend(GATES.iter().filter(|g| g.0 == level).map(|g| Link { item: g.1.to_string(), low: g.2, high: g.3, one_way: false }));
    if std::env::var("PROBE_GAPS").is_ok() {
        links.extend(super::bridges::gaps(&map.grid));
    }
    let from = std::env::var("PROBE_FROM").expect("PROBE_FROM");
    let v: Vec<f64> = from.split(',').filter_map(|x| x.parse().ok()).collect();
    let start: Pos = if v.len() == 3 { [v[0], v[1], v[2]] } else { at(&from).expect("the start") };
    println!("== {level} from {start:?}: {} links, {} lead where the files do not say", links.len(), nowhere.len());
    for n in &nowhere {
        println!("   nowhere: {n}");
    }
    let tiles = crate::map::tiles::tiles(&map.grid);
    for a in crate::map::areas(&dir).iter().filter(|a| a.land == level) {
        let ground: Vec<Pos> = tiles.iter().map(|t| t.spot).filter(|s| a.holds(*s)).collect();
        let step = (ground.len() / 12).max(1);
        let mut best: Option<(f64, Vec<String>, Pos)> = None;
        for spot in ground.iter().step_by(step) {
            if let Some(route) = route_for(&map.grid, start, *spot, &links, Avoid::default(), leap) {
                let used: Vec<String> = route
                    .legs
                    .iter()
                    .filter_map(|l| match l {
                        Leg::Use(item, p) => Some(format!(
                            "{}{} -> [{:.0},{:.0},{:.0}]",
                            if item.is_empty() { "a climb" } else { item },
                            locks.get(item).map(|k| format!(" (key {k})")).unwrap_or_default(),
                            p[0],
                            p[1],
                            p[2]
                        )),
                        _ => None,
                    })
                    .collect();
                if best.as_ref().is_none_or(|(short, ..)| route.short < *short) {
                    best = Some((route.short, used, *spot));
                }
                if best.as_ref().is_some_and(|(short, ..)| *short < 3.0) {
                    break;
                }
            }
        }
        match best {
            Some((short, used, spot)) if short < 6.0 => println!("ok   {} ({}): {:?} to [{:.0},{:.0},{:.0}]", a.name, a.level, used, spot[0], spot[1], spot[2]),
            Some((short, used, spot)) => println!("SHORT {} ({}): {short:.0} m short of [{:.0},{:.0},{:.0}] by {used:?}; {} tiles", a.name, a.level, spot[0], spot[1], spot[2], ground.len()),
            None => println!("NONE {} ({}): {} tiles", a.name, a.level, ground.len()),
        }
    }
}

/// PROBE: the objects of PROBE_LAND whose names hold PROBE_NAME, with where the files put them.
#[test]
#[ignore]
fn probe_the_objects_named() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let word = std::env::var("PROBE_NAME").expect("PROBE_NAME").to_ascii_lowercase();
    let folders: Vec<&str> = std::iter::once(level.as_str()).chain(objects::parts_of(&level).iter().copied()).collect();
    for (guid, (name, at)) in placed(&paks, &folders).iter().filter(|(_, (n, _))| word.split('|').any(|w| n.to_ascii_lowercase().contains(w))) {
        println!("OBJ {name}_{guid} [{:.1}, {:.1}, {:.1}]", at[0], at[1], at[2]);
    }
}

/// PROBE: the packages' files whose names hold PROBE_FILE, written under PROBE_OUT.
#[test]
#[ignore]
fn probe_dump_files() {
    let dir = crate::host::launch::default_game_dir();
    let word = std::env::var("PROBE_FILE").expect("PROBE_FILE");
    let out = std::path::PathBuf::from(std::env::var("PROBE_OUT").expect("PROBE_OUT"));
    for pak in &pak::packages(&pak::data_dir(&dir)) {
        for entry in pak.entries.iter().filter(|e| word.split('|').any(|w| e.name.contains(w))) {
            let Ok(bytes) = pak.read(entry) else { continue };
            let to = out.join(entry.name.replace('/', "__"));
            let _ = std::fs::write(&to, bytes);
            println!("FILE {}", entry.name);
        }
    }
}

/// The links of `level` as the live chart builds them, from the files alone (positions the files give), less those whose names hold
/// one of `skip`.
fn live_links(paks: &[pak::Pak], level: &str, map: &crate::map::LevelMap, skip: &[String]) -> (Vec<Link>, HashMap<String, (String, Pos)>) {
    let folders: Vec<&str> = std::iter::once(level).chain(objects::parts_of(level).iter().copied()).collect();
    let known = placed(paks, &folders);
    let at = |id: &str| known.get(guid(id)).map(|(_, p)| *p).or_else(|| map.spots.get(guid(id)).copied());
    let holes = ["SmallHole", "TinyHole", "GoblinHole", "ThieflingSmall", "InvisibleHelper"];
    let mut links: Vec<Link> = Vec::new();
    for o in &map.objects {
        let id = o.id();
        match &o.teleport {
            Some(to) if !holes.iter().any(|h| id.contains(h)) => {
                if let (Some(low), Some(high)) = (at(&id), at(to)) {
                    links.push(Link { item: id, low, high, one_way: true });
                }
            }
            Some(_) => {}
            None if o.name.to_ascii_lowercase().contains("ladder") => {
                if let Some((low, high)) = at(&id).and_then(|p| other_end(&map.grid, p, &id).map(|far| (p, far))) {
                    links.push(Link { item: id, low, high, one_way: false });
                }
            }
            None => {}
        }
    }
    for (item, stand, to) in super::passages::STORY_WAYS {
        if let (Some(low), Some(high)) = (at(stand), at(to)) {
            links.retain(|l| l.item != item);
            links.push(Link { item: item.to_string(), low, high, one_way: true });
        }
    }
    links.extend(CLIMBS.iter().filter(|c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2, one_way: false }));
    links.extend(LEAPS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
    links.extend(GATES.iter().filter(|g| g.0 == level).map(|g| Link { item: g.1.to_string(), low: g.2, high: g.3, one_way: false }));
    links.extend(super::ladders::CROSSINGS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
    links.extend(super::ladders::DROPS.iter().filter(|d| d.0 == level).map(|d| Link { item: crate::map::route::FALL.to_string(), low: d.2, high: d.1, one_way: false }));
    if std::env::var("PROBE_GAPS").is_ok() {
        links.extend(super::bridges::gaps(&map.grid));
    }
    links.retain(|l| !skip.iter().any(|s| !s.is_empty() && l.item.contains(s.as_str())));
    (links, known)
}

/// PROBE: the unseen ground of PROBE_LAND (memory.json's `explored`), which a way from PROBE_FROM reaches and which not, in clusters;
/// for each cluster no way reaches, the reached ground nearest it. PROBE_SKIP: links left out (comma-separated parts of names).
#[test]
#[ignore]
fn probe_the_unseen() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let leap: f64 = std::env::var("PROBE_LEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(4.5);
    let skip: Vec<String> = std::env::var("PROBE_SKIP").unwrap_or_default().split(',').map(str::to_string).collect();
    let map = crate::map::load(&dir, &level).expect("a map");
    let (links, _) = live_links(&paks, &level, &map, &skip);
    let starts: Vec<Pos> = std::env::var("PROBE_FROM")
        .expect("PROBE_FROM")
        .split(';')
        .map(|s| {
            let v: Vec<f64> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    let all_costs: Vec<crate::map::route::Costs> = starts.iter().filter_map(|s| crate::map::route::costs(&map.grid, *s, &links, Avoid::default(), leap)).collect();
    for (s, c) in starts.iter().zip(&all_costs) {
        println!("== {level} from {s:?}: {} links, {} cells of {} reached", links.len(), c.reached(), map.grid.len());
    }
    struct Union<'a>(&'a [crate::map::route::Costs]);
    impl Union<'_> {
        fn get(&self, grid: &crate::map::grid::Grid, node: crate::map::grid::Node) -> Option<f32> {
            self.0.iter().find_map(|c| c.get(grid, node))
        }
    }
    let costs = Union(&all_costs);
    let state = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/bg3bot/memory.json");
    let memory: serde_json::Value = serde_json::from_slice(&std::fs::read(state).unwrap()).unwrap();
    let seen: std::collections::HashSet<[i32; 3]> =
        memory["explored"][&level].as_array().map(|a| a.iter().filter_map(|k| serde_json::from_value::<[i32; 3]>(k.clone()).ok()).collect()).unwrap_or_default();
    let all: Vec<crate::map::tiles::Tile> = crate::play::story::guide::spots(&level, &map.grid).into_iter().chain(crate::map::tiles::tiles(&map.grid)).collect();
    let unseen: Vec<_> = all.iter().filter(|t| !seen.contains(&t.key)).collect();
    let reached = |p: Pos| map.grid.nearest(p, 4.0).and_then(|n| costs.get(&map.grid, n)).is_some();
    let (open, shut): (Vec<&crate::map::tiles::Tile>, Vec<&crate::map::tiles::Tile>) = unseen.iter().copied().partition(|t| reached(t.spot));
    println!("   {} spots, {} seen, {} unseen: {} a way reaches, {} none does", all.len(), all.len() - unseen.len(), unseen.len(), open.len(), shut.len());
    // (Clusters: each spot joins the first cluster with a member within 40 m.)
    let mut clusters: Vec<Vec<Pos>> = Vec::new();
    for t in &shut {
        match clusters.iter_mut().find(|c| c.iter().any(|p| crate::bridge::osi::flat_distance(*p, t.spot) < 40.0 && (p[1] - t.spot[1]).abs() < 20.0)) {
            Some(c) => c.push(t.spot),
            None => clusters.push(vec![t.spot]),
        }
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.len()));
    // The reached cells, sampled: for the nearest reached ground to each cluster.
    let mut reached_cells: Vec<Pos> = Vec::new();
    for ((e, n), floors) in map.grid.places() {
        if e % 4 != 0 || n % 4 != 0 {
            continue;
        }
        for k in 0..floors.len() {
            let node = (e, n, k as u8);
            if costs.get(&map.grid, node).is_some() {
                reached_cells.push(map.grid.position(node));
            }
        }
    }
    for c in clusters.iter().take(std::env::var("PROBE_CLUSTERS").ok().and_then(|v| v.parse().ok()).unwrap_or(25)) {
        let mid = [c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64, c.iter().map(|p| p[1]).sum::<f64>() / c.len() as f64, c.iter().map(|p| p[2]).sum::<f64>() / c.len() as f64];
        let near = reached_cells.iter().min_by(|a, b| crate::bridge::osi::flat_distance(**a, mid).total_cmp(&crate::bridge::osi::flat_distance(**b, mid)));
        let spots: Vec<String> = c.iter().take(6).map(|p| format!("[{:.0},{:.0},{:.0}]", p[0], p[1], p[2])).collect();
        println!(
            "   {} about [{:.0}, {:.0}, {:.0}]: nearest reached [{}] ({:.0} m); {}",
            c.len(),
            mid[0],
            mid[1],
            mid[2],
            near.map_or(String::new(), |p| format!("{:.1}, {:.1}, {:.1}", p[0], p[1], p[2])),
            near.map_or(f64::NAN, |p| crate::bridge::osi::flat_distance(*p, mid)),
            spots.join(" ")
        );
    }
}

/// PROBE: the way from PROBE_FROM to PROBE_TO (x,y,z each) on PROBE_LAND with the live links (PROBE_SKIP as above), leg by leg.
#[test]
#[ignore]
fn probe_way() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let leap: f64 = std::env::var("PROBE_LEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(4.5);
    let skip: Vec<String> = std::env::var("PROBE_SKIP").unwrap_or_default().split(',').map(str::to_string).collect();
    let map = crate::map::load(&dir, &level).expect("a map");
    let (mut links, _) = live_links(&paks, &level, &map, &skip);
    if let Ok(extra) = std::env::var("PROBE_LINK") {
        // a;b[;one] (x,y,z each): a link more
        let ends: Vec<Vec<f64>> = extra.split(';').map(|e| e.split(',').filter_map(|x| x.parse().ok()).collect()).collect();
        links.push(Link { item: "extra".into(), low: [ends[0][0], ends[0][1], ends[0][2]], high: [ends[1][0], ends[1][1], ends[1][2]], one_way: ends.len() > 2 });
    }
    let p = |name: &str| -> Pos {
        let v: Vec<f64> = std::env::var(name).expect(name).split(',').filter_map(|x| x.parse().ok()).collect();
        [v[0], v[1], v[2]]
    };
    let (from, to) = (p("PROBE_FROM"), p("PROBE_TO"));
    let drop_leap: Option<f64> = std::env::var("PROBE_DROP").ok().and_then(|v| v.parse().ok());
    let company: u8 = std::env::var("PROBE_COMPANY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    match route_for(&map.grid, from, to, &links, Avoid { drop_leap, company, ..Avoid::default() }, leap) {
        None => println!("no ground under the start"),
        Some(route) => {
            println!("way: {:.2} m short, {} legs", route.short, route.legs.len());
            let mut last: Option<Pos> = None;
            let every: f64 = std::env::var("PROBE_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(15.0);
            for leg in &route.legs {
                match leg {
                    Leg::Walk(p) => {
                        if last.is_none_or(|l| crate::bridge::osi::flat_distance(l, *p) > every || (l[1] - p[1]).abs() > 1.5) {
                            println!("  walk [{:.2}, {:.2}, {:.2}]", p[0], p[1], p[2]);
                            last = Some(*p);
                        }
                    }
                    Leg::Use(item, p) => {
                        println!("  use {item} -> [{:.2}, {:.2}, {:.2}]", p[0], p[1], p[2]);
                        last = Some(*p);
                    }
                    Leg::Jump(p) => {
                        println!("  jump -> [{:.2}, {:.2}, {:.2}]", p[0], p[1], p[2]);
                        last = Some(*p);
                    }
                }
            }
        }
    }
}

/// PROBE: the floors of the cells in the box PROBE_BOX (x0,x1,z0,z1), every PROBE_STEP metres (default 1), heights between PROBE_Y
/// (y0,y1) if given.
#[test]
#[ignore]
fn probe_floors() {
    let dir = crate::host::launch::default_game_dir();
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let map = crate::map::load(&dir, &level).expect("a map");
    let b: Vec<f64> = std::env::var("PROBE_BOX").expect("PROBE_BOX").split(',').filter_map(|x| x.parse().ok()).collect();
    let step: f64 = std::env::var("PROBE_STEP").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let ys: Vec<f64> = std::env::var("PROBE_Y").unwrap_or_else(|_| "-1e9,1e9".into()).split(',').filter_map(|x| x.parse().ok()).collect();
    let mut z = b[3];
    while z >= b[2] {
        let mut row = format!("z {z:7.2}:");
        let mut x = b[0];
        while x <= b[1] {
            let (e, n) = crate::map::grid::place_of(x, z);
            let floors: Vec<String> = map.grid.floors(e, n).iter().filter(|h| f64::from(**h) >= ys[0] && f64::from(**h) <= ys[1]).map(|h| format!("{h:.1}")).collect();
            row.push_str(&format!(" {:>11}", if floors.is_empty() { "-".to_string() } else { floors.join("/") }));
            x += step;
        }
        println!("{row}");
        z -= step;
    }
    let mut x = b[0];
    let mut head = "x        :".to_string();
    while x <= b[1] {
        head.push_str(&format!(" {x:>11.2}"));
        x += step;
    }
    println!("{head}");
}

/// PROBE: the objects of PROBE_LAND's map whose names hold PROBE_NAME, with where each leads (its file's teleport target).
#[test]
#[ignore]
fn probe_teleports_named() {
    let dir = crate::host::launch::default_game_dir();
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let word = std::env::var("PROBE_NAME").expect("PROBE_NAME").to_ascii_lowercase();
    let map = crate::map::load(&dir, &level).expect("a map");
    for o in map.objects.iter().filter(|o| word.split('|').any(|w| o.name.to_ascii_lowercase().contains(w))) {
        println!("TP {} -> {:?} (spot {:?})", o.id(), o.teleport, o.teleport.as_ref().and_then(|t| map.spots.get(guid(t))));
    }
}

/// PROBE: the areas of PROBE_LAND whose names hold PROBE_NAME, with their listed names, levels and outlines' boxes.
#[test]
#[ignore]
fn probe_areas_named() {
    let dir = crate::host::launch::default_game_dir();
    let land = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let word = std::env::var("PROBE_NAME").unwrap_or_default().to_ascii_lowercase();
    for a in crate::map::areas(&dir).iter().filter(|a| a.land == land && word.split('|').any(|w| a.name.to_ascii_lowercase().contains(w) || a.listed.to_ascii_lowercase().contains(w))) {
        let xs = a.zone.ground.iter().map(|g| g[0]);
        let zs = a.zone.ground.iter().map(|g| g[1]);
        let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
        let (z0, z1) = (zs.clone().fold(f64::MAX, f64::min), zs.fold(f64::MIN, f64::max));
        println!("AREA {} listed {} level {} x {x0:.0}..{x1:.0} z {z0:.0}..{z1:.0} y {:.0}..{:.0}", a.name, a.listed, a.level, a.zone.low, a.zone.high);
    }
}

/// PROBE: per area of PROBE_LAND (the game's table), how many spots it holds, how many are seen (memory.json), and of the unseen how many
/// a way from any of PROBE_FROM reaches; with the largest clusters of what none does (PROBE_CLUSTERS per area).
#[test]
#[ignore]
fn probe_areas_unseen() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let leap: f64 = std::env::var("PROBE_LEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(4.5);
    let skip: Vec<String> = std::env::var("PROBE_SKIP").unwrap_or_default().split(',').map(str::to_string).collect();
    let map = crate::map::load(&dir, &level).expect("a map");
    let (mut links, _) = live_links(&paks, &level, &map, &skip);
    if let Ok(extra) = std::env::var("PROBE_LINKS_MORE") {
        for one in extra.split('|') {
            let ends: Vec<Vec<f64>> = one.split(';').map(|e| e.split(',').filter_map(|x| x.parse().ok()).collect()).collect();
            links.push(Link { item: "extra".into(), low: [ends[0][0], ends[0][1], ends[0][2]], high: [ends[1][0], ends[1][1], ends[1][2]], one_way: ends.len() > 2 });
        }
    }
    let starts: Vec<Pos> = std::env::var("PROBE_FROM")
        .expect("PROBE_FROM")
        .split(';')
        .map(|s| {
            let v: Vec<f64> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    let state = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/bg3bot/memory.json");
    let memory: serde_json::Value = serde_json::from_slice(&std::fs::read(state).unwrap()).unwrap();
    let no_jump: Vec<Pos> = if std::env::var("PROBE_NOJUMP").is_ok() {
        memory["refused_jumps"].as_array().map(|a| a.iter().filter_map(|k| serde_json::from_value::<[f64; 3]>(k.clone()).ok()).collect()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let ground: f64 = std::env::var("PROBE_ON_GROUND").ok().and_then(|v| v.parse().ok()).unwrap_or(1e9);
    let only: Option<Vec<usize>> = std::env::var("PROBE_NOJUMP_ONLY").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect());
    let no_jump: Vec<Pos> = no_jump.into_iter().filter(|p| map.grid.nearest(*p, ground).is_some()).enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(i))).map(|(_, p)| p).collect();
    for p in &no_jump {
        println!("NOJUMP [{:.1}, {:.1}, {:.1}] ground {:?}", p[0], p[1], p[2], map.grid.nearest_of(*p, 50.0, |_| true).map(|(d, _)| (d * 10.0).round() / 10.0));
    }
    let drop_leap: Option<f64> = std::env::var("PROBE_DROP").ok().and_then(|v| v.parse().ok());
    let company: u8 = std::env::var("PROBE_COMPANY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let avoid = Avoid { no_jump: &no_jump, drop_leap, company, ..Avoid::default() };
    let all_costs: Vec<crate::map::route::Costs> = starts.iter().filter_map(|s| crate::map::route::costs(&map.grid, *s, &links, avoid, leap)).collect();
    for (s, c) in starts.iter().zip(&all_costs) {
        println!("== {level} from {s:?}: {} links, {} no-jump spots, {} cells of {} reached", links.len(), no_jump.len(), c.reached(), map.grid.len());
    }
    let seen: std::collections::HashSet<[i32; 3]> =
        memory["explored"][&level].as_array().map(|a| a.iter().filter_map(|k| serde_json::from_value::<[i32; 3]>(k.clone()).ok()).collect()).unwrap_or_default();
    let all: Vec<crate::map::tiles::Tile> = crate::play::story::guide::spots(&level, &map.grid).into_iter().chain(crate::map::tiles::tiles(&map.grid)).collect();
    let reached = |p: Pos| map.grid.nearest(p, 4.0).and_then(|n| all_costs.iter().find_map(|c| c.get(&map.grid, n))).is_some();
    let areas: Vec<crate::map::Area> = crate::map::areas(&dir).into_iter().filter(|a| a.land == level).collect();
    let per = std::env::var("PROBE_CLUSTERS").ok().and_then(|v| v.parse().ok()).unwrap_or(3usize);
    let mut rows: Vec<(String, Vec<&crate::map::tiles::Tile>)> = areas.iter().map(|a| (format!("{} ({})", a.name, a.listed), all.iter().filter(|t| a.holds(t.spot)).collect())).collect();
    rows.push(("(no area)".into(), all.iter().filter(|t| !areas.iter().any(|a| a.holds(t.spot))).collect()));
    for (name, tiles) in rows {
        let unseen: Vec<&&crate::map::tiles::Tile> = tiles.iter().filter(|t| !seen.contains(&t.key)).collect();
        let shut: Vec<Pos> = unseen.iter().filter(|t| !reached(t.spot)).map(|t| t.spot).collect();
        let guided = tiles.iter().filter(|t| crate::play::story::guide::guided(t.key)).count();
        println!("AREA {name}: {} spots ({guided} guide), {} seen, {} unseen: {} a way reaches, {} none does", tiles.len(), tiles.len() - unseen.len(), unseen.len(), unseen.len() - shut.len(), shut.len());
        let mut clusters: Vec<Vec<Pos>> = Vec::new();
        for p in shut {
            match clusters.iter_mut().find(|c| c.iter().any(|q| crate::bridge::osi::flat_distance(*q, p) < 40.0 && (q[1] - p[1]).abs() < 20.0)) {
                Some(c) => c.push(p),
                None => clusters.push(vec![p]),
            }
        }
        clusters.sort_by_key(|c| std::cmp::Reverse(c.len()));
        for c in clusters.iter().take(per) {
            let spots: Vec<String> = c.iter().take(5).map(|p| format!("[{:.0},{:.0},{:.0}]", p[0], p[1], p[2])).collect();
            println!("      {} unreached: {}", c.len(), spots.join(" "));
        }
    }
}

/// PROBE: for the links of PROBE_LAND whose item holds PROBE_NAME, the floors their ends join (within the router's reach) and whether
/// a walk from PROBE_FROM reaches each.
#[test]
#[ignore]
fn probe_link_ends() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let word = std::env::var("PROBE_NAME").expect("PROBE_NAME");
    let map = crate::map::load(&dir, &level).expect("a map");
    let (links, _) = live_links(&paks, &level, &map, &[]);
    let v: Vec<f64> = std::env::var("PROBE_FROM").expect("PROBE_FROM").split(',').filter_map(|x| x.parse().ok()).collect();
    let costs = crate::map::route::costs(&map.grid, [v[0], v[1], v[2]], &links, Avoid::default(), 4.5).expect("costs");
    for l in links.iter().filter(|l| word.split('|').any(|w| l.item.contains(w))) {
        for (end, at) in [("low", l.low), ("high", l.high)] {
            let node = map.grid.nearest(at, crate::map::route::LINK_REACH);
            println!(
                "END {} {end} {:?}: floor {:?}, reached {:?}",
                l.item,
                at,
                node.map(|n| map.grid.position(n)),
                node.and_then(|n| costs.get(&map.grid, n))
            );
        }
    }
}

/// PROBE: the links of PROBE_LAND an end of which joins a floor no walk from PROBE_FROM (';'-separated) reaches while reached ground lies
/// within 15 m of that end: doors whose own spot lies on a sliver of floor cut off from the ground before them.
#[test]
#[ignore]
fn probe_cut_off_ends() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let map = crate::map::load(&dir, &level).expect("a map");
    let (links, _) = live_links(&paks, &level, &map, &[]);
    let starts: Vec<Pos> = std::env::var("PROBE_FROM")
        .expect("PROBE_FROM")
        .split(';')
        .map(|s| {
            let v: Vec<f64> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    let all: Vec<crate::map::route::Costs> = starts.iter().filter_map(|s| crate::map::route::costs(&map.grid, *s, &links, Avoid::default(), 4.5)).collect();
    let reached = |n: crate::map::grid::Node| all.iter().any(|c| c.get(&map.grid, n).is_some());
    for l in &links {
        let ends: Vec<(&str, Pos)> = if l.one_way { vec![("low", l.low)] } else { vec![("low", l.low), ("high", l.high)] };
        for (end, at) in ends {
            let Some(node) = map.grid.nearest(at, crate::map::route::LINK_REACH) else { continue };
            if reached(node) {
                continue;
            }
            if let Some((d, near)) = map.grid.nearest_of(at, 15.0, |n| reached(n)) {
                println!("CUT {} {end} {:?}: joins {:?} (cut off); reached ground {:.1} m off at {:?}", l.item, at, map.grid.position(node), d, map.grid.position(near));
            }
        }
    }
}

/// PROBE: for every one-way link of PROBE_LAND, its best way back (both ends near, the larger of the two flat distances) when under
/// 25 m and over 10, with whether its own floor is joined to the way back's landing within 25 m.
#[test]
#[ignore]
fn probe_pairs() {
    let dir = crate::host::launch::default_game_dir();
    let paks = pak::packages(&pak::data_dir(&dir));
    let level = std::env::var("PROBE_LAND").unwrap_or_else(|_| "WLD_Main_A".to_string());
    let map = crate::map::load(&dir, &level).expect("a map");
    let (links, _) = live_links(&paks, &level, &map, &[]);
    let grid = &map.grid;
    for link in links.iter().filter(|l| l.one_way) {
        let best = links
            .iter()
            .filter(|b| b.item != link.item && b.one_way)
            .map(|b| (flat_distance(b.low, link.high).max(flat_distance(b.high, link.low)), b))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((d, back)) = best.filter(|(d, _)| *d >= 10.0 && *d < 25.0) else { continue };
        let own = grid.nearest(link.low, crate::map::route::LINK_REACH).map(|n| grid.position(n));
        let joined = own.is_some_and(|own| crate::map::route::joined_within(grid, own, back.high, 25.0));
        println!("PAIR {:.1} {} (own {:?}) back {} lands {:?}: joined {joined}, rise {:.1}", d, link.item, own, back.item, back.high, back.high[1] - link.low[1]);
    }
}
