//! PROBE (temporary).
use crate::map::grid::place_of;
use crate::map::route::{route_for, Avoid, Leg};

#[test]
#[ignore]
fn zprobe_floor() {
    let dir = crate::host::launch::default_game_dir();
    let map = crate::map::load(&dir, "CTY_Main_A").unwrap();
    let spot = |v: &str| -> [f64; 3] {
        let p: Vec<f64> = v.split(',').map(|x| x.trim().parse().unwrap()).collect();
        [p[0], p[1], p[2]]
    };
    if let Ok(window) = std::env::var("PROBE_WINDOW") {
        let w: Vec<f64> = window.split(',').map(|x| x.parse().unwrap()).collect();
        let (lo, hi) = (w[4], w[5]);
        let mut z = w[3];
        while z >= w[2] {
            let mut row = format!("{z:7.1} ");
            let mut x = w[0];
            while x <= w[1] {
                let (e, n) = place_of(x, z);
                let f: Vec<f32> = map.grid.floors(e, n).iter().copied().filter(|h| f64::from(*h) >= lo && f64::from(*h) <= hi).collect();
                row.push_str(&match f.last() { Some(h) => format!("{:4.0}", f64::from(*h) * 10.0 - lo * 10.0), None => "   .".into() });
                x += 0.5;
            }
            println!("{row}");
            z -= 0.5;
        }
    }
    for pair in std::env::var("PROBE_WAYS").unwrap_or_default().split(';').filter(|s| !s.is_empty()) {
        let (a, b) = pair.split_once('>').unwrap();
        let way = route_for(&map.grid, spot(a), spot(b), &[], Avoid::default(), 4.5);
        match way {
            Some(w) => {
                let jumps = w.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).count();
                println!("{a} > {b}: short {:.1}, {} legs, {jumps} jumps, last {:?}", w.short, w.legs.len(), w.legs.last());
            }
            None => println!("{a} > {b}: none"),
        }
    }
}

#[test]
#[ignore]
fn zprobe_live() {
    use crate::bridge::osi::flat_distance;
    let bridge = crate::bridge::Bridge::new(15541);
    let mut player = crate::play::Player::new(bridge, None);
    player.travel.chart.maps.game_dir = Some(crate::host::launch::default_game_dir());
    player.read_events().unwrap();
    let host = crate::play::story::host(&mut player).unwrap().unwrap();
    let spot = |v: &str| -> [f64; 3] {
        let p: Vec<f64> = v.split(',').map(|x| x.trim().parse().unwrap()).collect();
        [p[0], p[1], p[2]]
    };
    let map = super::ready(&mut player, &host).unwrap().unwrap();
    let usable = super::usable(&mut player).unwrap();
    let near = spot(&std::env::var("PROBE_NEAR").unwrap());
    for l in player.travel.chart.fixtures.gaps.0.iter().filter(|l| flat_distance(l.low, near) < 8.0) {
        println!("gap {:?} {:?} usable {}", l.low, l.high, usable.iter().any(|u| u.low == l.low && u.high == l.high));
    }
    for (id, at) in player.travel.chart.fixtures.doors.iter().filter(|(_, at)| flat_distance(*at, near) < 12.0) {
        println!("door {id} {at:?}");
    }
    println!("bars near: {:?}", super::shut_bars(&mut player, &map.grid).iter().filter(|b| flat_distance(b[0], near) < 12.0).collect::<Vec<_>>());
    println!("kept off near: {:?}", super::kept_off(&mut player, &map.grid).iter().filter(|b| flat_distance(b.0, near) < 12.0).collect::<Vec<_>>());
    for pair in std::env::var("PROBE_WAYS").unwrap_or_default().split(';').filter(|s| !s.is_empty()) {
        let (a, b) = pair.split_once('>').unwrap();
        println!("{a} > {b}: {:?}", super::measure::way_there(&mut player, &host, spot(a), spot(b)).unwrap());
        println!("   end {:?}", super::measure::way_end(&mut player, &host, spot(a), spot(b)).unwrap());
    }
}
