//! Which waypoint a tour of the region's waypoints takes, read off the open map: the one the journey asked for by name, or one not
//! tried yet for the walk that is stuck, chosen by where the journey is to set the party down (see [`heading`]).

use std::collections::BTreeMap;

use super::walks::nearest_by_walk;
use super::{kept_from, stands, CLOSE, KEPT_FROM, POCKET, REGIONS, TRAVELLED};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::play::Player;

/// The name on a waypoint's button, as the waypoint is known by (the map writes one of them with a space at its end).
pub(super) fn title(button: &Node) -> Option<&str> {
    button.first_text().map(str::trim)
}

/// The button of the waypoint named `place` on the map (its id and name), in whatever region.
pub(super) fn named(screen: &Screen, place: &str) -> Option<(i64, String)> {
    let map = screen.widget("JournalMap")?;
    map.walk().into_iter().find(|n| n.name == "WaypointEntryButton" && title(n) == Some(place.trim())).map(|n| (n.id, place.to_string()))
}

/// A waypoint's button on the map: its id and the waypoint's name.
type Button = (i64, String);

/// What a tour of the region's waypoints is to set the party down near.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Heading {
    /// the pocket the party is leaving (the waypoint nearest it is the one taken)
    Pocket,
    /// what the journey, or the objective (a hunt's prey), is for
    Target,
    /// where the party stands: the journey is for nothing farther (a walk stuck, harm, the party parted)
    Party,
}

/// Where a travel is wanted to lead near: its target, else the objective's, else a hunt's prey, else where the party stands. (Without
/// the last, the tours of exploring and hunting, for a walk stuck, harm or a companion parted, had nowhere to head for, and took the
/// first waypoint of the map's list every time: the Roadside Cliffs, the first one found, six times in a day from all over the land and
/// the Underdark, 2026-12-18. A player stuck takes the waypoint nearest him.)
fn heading(player: &mut Player) -> Result<(Option<Pos>, Heading), BridgeError> {
    if player.story.waypoints.target == POCKET {
        return Ok((player.story.waypoints.fled, Heading::Pocket));
    }
    if let Some(at) = player.bridge.position(&player.story.waypoints.target).ok().flatten() {
        return Ok((Some(at), Heading::Target));
    }
    let hunt = player.story.current().is_some_and(|o| o.goal == crate::play::story::walkthrough::Goal::Hunt);
    let aim = player.story.current().and_then(|o| crate::play::story::target(&o.goal)).or(if hunt { player.story.hunt.prey() } else { None }).map(str::to_string);
    if let Some(at) = aim.map_or(Ok(None), |aim| player.bridge.position(&aim))? {
        return Ok((Some(at), Heading::Target));
    }
    Ok((stands(player)?, Heading::Party))
}

/// The waypoint button to click on the map (its id and name), of the region's group and not tried yet: the one known
/// to be nearest `near` when it is close by, else the first not known yet, else the nearest known. Where `near` is where the party
/// stands (`party`), the nearest known whatever its distance.
fn choose(screen: &Screen, region: Option<&str>, tried: &[String], places: &BTreeMap<String, Pos>, near: Option<Pos>, party: bool) -> Option<(i64, String)> {
    let candidates = untried(screen, region, tried);
    let Some(near) = near else { return candidates.into_iter().next() };
    // (Height counts double: a floor above is far.)
    let far = |at: &Pos| ((at[0] - near[0]).powi(2) + (at[2] - near[2]).powi(2) + (2.0 * (at[1] - near[1])).powi(2)).sqrt();
    let nearest = candidates.iter().filter_map(|c| places.get(&c.1).map(|at| (far(at), c))).min_by(|a, b| a.0.total_cmp(&b.0));
    match nearest {
        Some((d, c)) if d <= CLOSE || party => Some(c.clone()),
        _ => candidates.iter().find(|c| !places.contains_key(&c.1)).or(nearest.map(|(_, c)| c)).cloned(),
    }
}

/// The waypoint button to click on a tour of the region's waypoints, and how it was chosen (for the log): never one the party stands by
/// (a journey there goes nowhere: one did at Grymforge, 2026-12-18); for a target, the one with the shortest walk to it, as a journey
/// the story asks for would take (a tour away from harm took the party to the Underdark's beach, and the story on to the Sussur tree
/// seventeen seconds later, 2026-12-18); for the party, the one nearest it.
pub(super) fn tour_pick(player: &mut Player, screen: &Screen, region: Option<&str>) -> Result<Option<(Button, String)>, BridgeError> {
    let (near, heading) = heading(player)?;
    let here = stands(player)?;
    let w = &player.story.waypoints;
    let shut = KEPT_FROM.iter().filter(|(name, _, _)| kept_from(player, name)).map(|(name, _, _)| name.to_string());
    // (Within what a journey has to move the party to count as made: one there is taken for one the party stood at already, out of a
    // pocket too, 26 m from Grymforge's waypoint at 22:03 on 2026-12-18.)
    let by = w.places.iter().filter(|(_, at)| here.is_some_and(|here| flat_distance(**at, here) < TRAVELLED)).map(|(name, _)| name.clone());
    let skip: Vec<String> = w.tried.iter().cloned().chain(shut).chain(by).collect();
    // (Out of a pocket, or for the party where it stands, to a waypoint on its own side of the ground where there is one: out of the worg pens it was set down among the myconids in the
    // Underdark, 316 m off and nearer than the goblins' camp on the map alone, with the land above half seen, 2026-12-25.)
    let across = if matches!(heading, Heading::Target) { Vec::new() } else { over_the_ground(player, near.or(here)) };
    let candidates = {
        let own: Vec<String> = skip.iter().cloned().chain(across.iter().cloned()).collect();
        let own = untried(screen, region, &own);
        if own.is_empty() {
            untried(screen, region, &skip)
        } else {
            own
        }
    };
    let skip: Vec<String> = if candidates.iter().any(|(_, name)| across.contains(name)) { skip } else { skip.into_iter().chain(across).collect() };
    if let (Some(to), Heading::Target, Some(host)) = (near, heading, player.story.host.clone()) {
        let names: Vec<String> = candidates.iter().map(|(_, name)| name.clone()).collect();
        if let Some((name, walk)) = nearest_by_walk(player, &host, to, &names)? {
            let pick = candidates.into_iter().find(|(_, n)| *n == name);
            return Ok(pick.map(|pick| (pick, format!("the shortest walk to where it is for, {walk:.0} m"))));
        }
    }
    let pick = choose(screen, region, &skip, &player.story.waypoints.places, near, heading == Heading::Party);
    let off = |name: &str| player.story.waypoints.places.get(name).zip(near).map(|(at, near)| flat_distance(*at, near));
    Ok(pick.map(|pick| {
        let how = match (heading, off(&pick.1)) {
            (_, None) if near.is_none() => "the first of the region's list not tried".to_string(),
            (_, None) => "one not known yet".to_string(),
            (Heading::Party, Some(d)) => format!("the waypoint nearest the party, {d:.0} m off"),
            (Heading::Pocket, Some(d)) => format!("the waypoint nearest the pocket, {d:.0} m off"),
            (Heading::Target, Some(d)) => format!("the nearest known to where it is for, {d:.0} m off"),
        };
        (pick, how)
    }))
}

/// The waypoints known that lie on the other side of the land's ground than `at`: beneath it, seen from above, and above it, seen from beneath.
fn over_the_ground(player: &Player, at: Option<Pos>) -> Vec<String> {
    let (Some(at), Some(land)) = (at, player.state.level.as_deref()) else { return Vec::new() };
    let below = |spot: Pos| crate::play::story::explore::areas::beneath(player, land, spot);
    let own = below(at);
    player.story.waypoints.places.iter().filter(|(_, spot)| below(**spot) != own).map(|(name, _)| name.clone()).collect()
}

/// The names of the region's waypoints the open map lists (the waypoints of the land the party is in).
pub(super) fn region_names(screen: &Screen, region: Option<&str>) -> Vec<String> {
    untried(screen, region, &[]).into_iter().map(|(_, name)| name).collect()
}

/// The region's waypoints not tried yet, in the map's order.
fn untried(screen: &Screen, region: Option<&str>, tried: &[String]) -> Vec<(i64, String)> {
    let (Some(map), Some(region)) = (screen.widget("JournalMap"), region) else { return Vec::new() };
    // The list of waypoints (the map's own labels name the same places) reads: a region's heading, its waypoints, the next
    // region's heading ... Only the region's own are meant (another region's is a journey the bot did not mean), and a heading
    // is a text on no button: one of the city's waypoints has the city's own name.
    let list = map.named("Waypoints").unwrap_or(map);
    let (mut under, mut buttons, mut found) = (None, std::collections::HashSet::new(), Vec::new());
    for n in list.walk() {
        if n.name == "WaypointEntryButton" {
            buttons.extend(n.walk().into_iter().map(|part| part.id));
            if let Some(name) = title(n).filter(|name| under == Some(region) && !tried.iter().any(|t| t == name)) {
                found.push((n.id, name.to_string()));
            }
        } else if !buttons.contains(&n.id) {
            under = n.text.as_deref().map(str::trim).and_then(|text| REGIONS.iter().map(|(_, heading)| *heading).find(|heading| *heading == text)).or(under);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::View;
    use serde_json::{json, Value};

    /// A waypoint entry button.
    fn entry(id: i64, name: &str) -> Value {
        json!({"id": id, "type": "ls.LSButton", "name": "WaypointEntryButton", "children": [{"id": id + 1000, "type": "TextBlock", "text": name}]})
    }

    #[test]
    fn the_region_s_untried_waypoint_is_picked() {
        let map = json!([
            {"id": 90, "type": "TextBlock", "text": "Trielta Crags"},
            {"id": 91, "type": "ItemsControl", "name": "Waypoints", "children": [
            {"id": 1, "type": "TextBlock", "text": "Wilderness"},
            {"id": 2, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(10, "Overgrown Ruins"), entry(11, "Roadside Cliffs")]},
            {"id": 3, "type": "TextBlock", "text": "Githyanki Crèche"},
            {"id": 4, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(12, "Trielta Crags"), entry(13, "Rosymorn Monastery")]},
            ]},
        ]);
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 0, "type": "ls.UICanvas", "children": [{"id": 5, "type": "ls.UIWidget", "name": "JournalMap", "children": map}]}}));
        let screen = Screen::new(vec![view]);
        let none = BTreeMap::new();
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &none, None, false), Some((12, "Trielta Crags".to_string())));
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &["Trielta Crags".to_string()], &none, None, false), Some((13, "Rosymorn Monastery".to_string())));
        assert_eq!(choose(&screen, Some("Wilderness"), &["Overgrown Ruins".to_string(), "Roadside Cliffs".to_string()], &none, None, false), None);
        // Known places: the one close to the target is taken; where none known is close, one not known yet.
        let known = BTreeMap::from([("Rosymorn Monastery".to_string(), [100.0, 0.0, 0.0])]);
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &known, Some([90.0, 0.0, 0.0]), false).map(|c| c.1), Some("Rosymorn Monastery".to_string()));
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &known, Some([900.0, 0.0, 0.0]), false).map(|c| c.1), Some("Trielta Crags".to_string()));
        // About the party: the nearest known, however far, never the first of the list.
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &known, Some([900.0, 0.0, 0.0]), true).map(|c| c.1), Some("Rosymorn Monastery".to_string()));
        assert_eq!(named(&screen, "Roadside Cliffs"), Some((11, "Roadside Cliffs".to_string())), "a named one, whatever the region");
        assert_eq!(named(&screen, "Blighted Village"), None);
    }

    #[test]
    fn a_tour_for_the_party_takes_the_waypoint_nearest_it_not_the_first_found() {
        // The wilderness's list as the map gave it on 2026-12-18 (the order they were found in) and where each stands.
        let names = ["Roadside Cliffs", "Emerald Grove Environs", "Blighted Village", "Underdark - Myconid Colony", "Underdark - Selûnite Outpost", "Underdark - Grymforge"];
        let at = [[223.0, 16.0, 326.0], [246.0, 24.0, 421.0], [34.0, 32.0, 393.0], [103.0, 47.0, -101.0], [180.0, 60.0, -235.0], [-646.0, 5.0, 383.0]];
        let buttons: Vec<Value> = names.iter().enumerate().map(|(i, name)| entry(10 + i as i64, name)).collect();
        let map = json!([{"id": 91, "type": "ItemsControl", "name": "Waypoints", "children": [
            {"id": 1, "type": "TextBlock", "text": "Wilderness"},
            {"id": 2, "type": "ItemsControl", "name": "RegionWaypoints", "children": buttons},
        ]}]);
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 0, "type": "ls.UICanvas", "children": [{"id": 5, "type": "ls.UIWidget", "name": "JournalMap", "children": map}]}}));
        let screen = Screen::new(vec![view]);
        let places: BTreeMap<String, Pos> = names.iter().zip(at).map(|(name, at)| (name.to_string(), at)).collect();
        let pick = |near: Option<Pos>, party: bool, skip: &[String]| choose(&screen, Some("Wilderness"), skip, &places, near, party).map(|c| c.1);
        // Stuck in the Underdark, about [254, 41, -8] (an exploring's walk, 21:14): not the Roadside Cliffs up on the surface.
        assert_eq!(pick(None, false, &[]).as_deref(), Some("Roadside Cliffs"), "with nowhere to head for, the first of the list (as it was)");
        assert_eq!(pick(Some([254.0, 41.0, -8.0]), true, &[]).as_deref(), Some("Underdark - Myconid Colony"));
        // In Grymforge, by its waypoint: the one it stands by is skipped (see `tour_pick`), and the next nearest taken.
        assert_eq!(pick(Some([-641.0, 0.0, 409.0]), true, &["Underdark - Grymforge".to_string()]).as_deref(), Some("Blighted Village"));
    }

    #[test]
    fn the_city_s_waypoints_are_found_under_its_heading() {
        let map = json!([{"id": 91, "type": "ItemsControl", "name": "Waypoints", "children": [
            {"id": 1, "type": "TextBlock", "text": "Wyrm's Crossing"},
            {"id": 2, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(10, "Rivington"), entry(11, "South Span of Wyrm's Crossing ")]},
            {"id": 3, "type": "TextBlock", "text": "Baldur's Gate"},
            {"id": 4, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(12, "Basilisk Gate"), entry(13, "Baldur's Gate")]},
        ]}]);
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 0, "type": "ls.UICanvas", "children": [{"id": 5, "type": "ls.UIWidget", "name": "JournalMap", "children": map}]}}));
        let screen = Screen::new(vec![view]);
        let heading = |level: &str| REGIONS.iter().find(|(of, _)| *of == level).map(|(_, name)| *name);
        let names = |level: &str| untried(&screen, heading(level), &[]).into_iter().map(|(_, name)| name).collect::<Vec<_>>();
        assert_eq!(names("CTY_Main_A"), ["Basilisk Gate", "Baldur's Gate"]);
        assert_eq!(names("BGO_Main_A"), ["Rivington", "South Span of Wyrm's Crossing"], "the name without the space at its end");
        assert_eq!(named(&screen, "South Span of Wyrm's Crossing").map(|n| n.0), Some(11));
        assert_eq!(named(&screen, "Baldur's Gate").map(|n| n.0), Some(13), "the waypoint, not the heading");
    }
}
