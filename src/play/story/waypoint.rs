//! Fast travel, as a player does it: the map (M), its list of the waypoints found, a click on one.
//!
//! When the walk gets no nearer its target for long (the way there runs by a ladder, a jump or a narrow ledge the
//! bot's ground survey cannot see), the party travels to another waypoint of the same region and walks on from there:
//! the map opens (`JournalMap`), the region's group of waypoint buttons (`RegionWaypoints`, under the region's name) is
//! found, and the first one not yet tried for this target is clicked. Each is tried once per target. The party is
//! chained together first (as a player drags the portraits together): a chained party travels as one, an unchained
//! member would be left behind. A travel the game refuses (enemies about) leaves the party where it was: that
//! waypoint is tried again a minute later.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.waypoint");

/// How long the map may take to open, or a travel to end, before the try is dropped.
const PATIENCE: Duration = Duration::from_secs(15);
/// How far the host must have gone for a travel to count as made.
const TRAVELLED: f64 = 30.0;
/// How long after the map closed on a waypoint's click the party is at the waypoint, if it is to move at all.
const ARRIVAL: Duration = Duration::from_secs(12);
/// How long after a refused travel the next is tried.
const RETRY: Duration = Duration::from_secs(60);
/// How long after a save the game hears keys again.
pub(crate) const AFTER_SAVE: Duration = Duration::from_millis(2500);
/// How long the map is given, once asked for, before its list is clicked (a click while it opens goes unheard).
const SETTLE: Duration = Duration::from_secs(2);
/// How long after a click on a waypoint the map may stay open before the click is given again.
const RECLICK: Duration = Duration::from_secs(3);

/// The name the map gives each level's waypoints (their group's heading).
const REGIONS: [(&str, &str); 6] = [
    ("WLD_Main_A", "Wilderness"),
    ("CRE_Main_A", "Githyanki Crèche"),
    ("SCL_Main_A", "Shadow-Cursed Lands"),
    ("INT_Main_A", "Wyrm's Crossing"),
    ("BGO_Main_A", "Rivington"),
    ("CTY_Main_A", "Lower City"),
];

/// Where a fast travel is.
#[derive(Debug, Clone, Default, PartialEq)]
enum Stage {
    /// none under way
    #[default]
    Idle,
    /// the map asked for (since when)
    Opening(Option<Instant>),
    /// a waypoint clicked: its name, when, and where the host stood
    Travelling(String, Instant, Option<crate::bridge::osi::Pos>),
}

/// What fast travel remembers.
#[derive(Debug, Clone, Default)]
pub struct Waypoints {
    /// the travel under way
    stage: Stage,
    /// the target the waypoints were tried for
    target: String,
    /// waypoints tried for it
    tried: Vec<String>,
    /// when a travel was last refused
    refused: Option<Instant>,
    /// which round of re-clicks the waypoint last had (counted in [`RECLICK`]s since the first click)
    reclicked: u64,
    /// the waypoint a travel is wanted to, by its name on the map (None: any untried one of the region)
    wanted: Option<String>,
}

impl Waypoints {
    /// Forgets a travel under way (a game loaded).
    pub fn loaded(&mut self) {
        self.stage = Stage::Idle;
    }
}

/// Starts a fast travel towards `target` (stuck walking there); whether one is to be tried (an untried waypoint may
/// be left: the map tells).
pub fn start(player: &mut Player, target: &str) -> bool {
    let w = &mut player.story.waypoints;
    if w.target != target {
        w.target = target.to_string();
        w.tried.clear();
    }
    if w.stage != Stage::Idle || w.tried.len() >= 6 || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    log_info!(LOG, "the walk to {target} is stuck: fast travel to another waypoint of the region");
    w.stage = Stage::Opening(None);
    true
}

/// Starts a fast travel to the waypoint named `place` on the map (in whatever region: a journey the walkthrough asks
/// for); whether one is started (not while one is under way, nor right after the game refused one).
pub fn travel(player: &mut Player, place: &str) -> bool {
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    log_info!(LOG, "fast travel to {place}, by the map");
    w.wanted = Some(place.to_string());
    w.stage = Stage::Opening(None);
    // (A journey to another region is asked about: the bot is the one asking.)
    player.asked = Some(Instant::now());
    true
}

/// Goes on with a fast travel under way; the step, or None when none is.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let stage = player.story.waypoints.stage.clone();
    match stage {
        Stage::Idle => Ok(None),
        Stage::Opening(since) => {
            if !screen.has_widget("JournalMap") {
                if since.is_some_and(|t| t.elapsed() > PATIENCE) {
                    log_info!(LOG, "the map did not open: no fast travel");
                    player.story.waypoints.stage = Stage::Idle;
                    return Ok(None);
                }
                if since.is_none() && player.saved_at.is_some_and(|t| t.elapsed() < AFTER_SAVE) {
                    // (The game hears no key while it saves: the map's would be lost.)
                    return Ok(Some(Step::Waited("the game is saving: the map in a moment".into())));
                }
                if since.is_none() {
                    player.story.waypoints.stage = Stage::Opening(Some(Instant::now()));
                    player.bridge.input(&json!([{ "key": "m" }]))?;
                }
                return Ok(Some(Step::Acted("opening the map".into())));
            }
            if since.is_none_or(|t| t.elapsed() < SETTLE) {
                return Ok(Some(Step::Waited("the map opens".into())));
            }
            let region = player.state.level.as_deref().and_then(|l| REGIONS.iter().find(|(lvl, _)| *lvl == l)).map(|(_, name)| *name);
            let wanted = player.story.waypoints.wanted.take();
            let pick = match &wanted {
                Some(place) => named(screen, place),
                None => choose(screen, region, &player.story.waypoints.tried),
            };
            let Some(pick) = pick else {
                match wanted {
                    Some(place) => {
                        log_info!(LOG, "the map shows no waypoint named {place}");
                        player.story.waypoints.refused = Some(Instant::now());
                    }
                    None => {
                        log_info!(LOG, "no waypoint of the region left to try");
                        player.story.waypoints.tried.push(String::new());
                    }
                }
                player.story.waypoints.stage = Stage::Idle;
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("closed the map".into())));
            };
            player.asked = Some(Instant::now());
            chain(player)?;
            log_info!(LOG, "fast travel to {}", pick.1);
            player.story.waypoints.tried.push(pick.1.clone());
            let at = match super::host(player)? {
                Some(h) => player.bridge.position(&h)?,
                None => None,
            };
            player.story.waypoints.stage = Stage::Travelling(pick.1, Instant::now(), at);
            player.story.waypoints.reclicked = 0;
            player.bridge.ui_act(&json!({ "click": { "id": pick.0 } }))?;
            Ok(Some(Step::Acted("travelled to a waypoint".into())))
        }
        Stage::Travelling(name, since, was) => {
            if screen.has_widget("JournalMap") && since.elapsed() >= RECLICK && since.elapsed() < PATIENCE {
                // The map still open: the click went unheard; given again (every few seconds).
                let tick = since.elapsed().as_secs() / RECLICK.as_secs();
                let last = player.story.waypoints.reclicked;
                if last != tick {
                    player.story.waypoints.reclicked = tick;
                    let button = screen.widget("JournalMap").and_then(|m| m.walk().into_iter().find(|n| n.name == "WaypointEntryButton" && n.first_text() == Some(name.as_str())).map(|n| n.id));
                    if let Some(id) = button {
                        log_info!(LOG, "the map is still open: clicking {name} again");
                        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                        return Ok(Some(Step::Acted("clicked a waypoint again".into())));
                    }
                }
            }
            if since.elapsed() < Duration::from_secs(6) || (screen.has_widget("JournalMap") && since.elapsed() < PATIENCE) {
                return Ok(Some(Step::Waited("travelling".into())));
            }
            let now = match super::host(player)? {
                Some(h) => player.bridge.position(&h)?,
                None => None,
            };
            let moved = match (was, now) {
                (Some(a), Some(b)) => crate::bridge::osi::flat_distance(a, b) >= TRAVELLED,
                _ => true,
            };
            let open = screen.has_widget("JournalMap");
            if !moved && since.elapsed() < if open { PATIENCE * 2 } else { ARRIVAL } {
                // The screen fades out and in before the party stands at the waypoint.
                return Ok(Some(Step::Waited("travelling".into())));
            }
            if open {
                player.bridge.input(&json!([{ "key": "escape" }]))?;
            }
            player.story.waypoints.stage = Stage::Idle;
            if let (Some(a), Some(b)) = (was, now) {
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED && !open {
                    // The map closed on the click and the party stands where it stood: at that waypoint already.
                    // (It stays among those tried: the next travel is to another.)
                    log_info!(LOG, "the party stood at {name} already");
                    return Ok(Some(Step::Acted("stood at the waypoint already".into())));
                }
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED {
                    // The game refused (enemies about, a fight): the party stands where it was; tried again later.
                    log_info!(LOG, "the travel to {name} did not happen: trying again in a minute");
                    player.story.waypoints.tried.retain(|t| *t != name);
                    player.story.waypoints.refused = Some(Instant::now());
                    return Ok(Some(Step::Acted("a travel was refused".into())));
                }
            }
            player.travel.forget_ways();
            Ok(Some(Step::Acted("arrived at a waypoint".into())))
        }
    }
}

/// Chains every party member to the host, as a player drags the portraits together (a chained party travels as one).
fn chain(player: &mut Player) -> Result<(), BridgeError> {
    let Some(host) = super::host(player)? else { return Ok(()) };
    for member in super::party(player)? {
        if same(&member, &host) {
            continue;
        }
        let together = player.bridge.query("InSamePartyGroup", &[json!(member), json!(host), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
        if !together {
            log_info!(LOG, "chaining {member} to the party");
            player.bridge.call("AttachToPartyGroup", &[json!(member), json!(host)])?;
        }
    }
    Ok(())
}

/// The button of the waypoint named `place` on the map (its id and name), in whatever region.
fn named(screen: &Screen, place: &str) -> Option<(i64, String)> {
    let map = screen.widget("JournalMap")?;
    map.walk().into_iter().find(|n| n.name == "WaypointEntryButton" && n.first_text() == Some(place)).map(|n| (n.id, place.to_string()))
}

/// The waypoint button to click on the map (its id and name): the first of the region's group not tried yet.
fn choose(screen: &Screen, region: Option<&str>, tried: &[String]) -> Option<(i64, String)> {
    let map = screen.widget("JournalMap")?;
    // The list of waypoints (the map's own labels name the same places) reads: a region's heading, its waypoints,
    // the next region's heading ...
    let list = map.named("Waypoints").unwrap_or(map);
    let texts: Vec<&str> = list.texts();
    // Only the region's own waypoints (another region's is a journey the bot did not mean).
    let start = Some(region.and_then(|r| texts.iter().position(|t| *t == r))?);
    let buttons: Vec<_> = list.walk().into_iter().filter(|n| n.name == "WaypointEntryButton").collect();
    for b in buttons {
        let Some(name) = b.first_text() else { continue };
        if tried.iter().any(|t| t == name) {
            continue;
        }
        // Within the region's part of the list: after its heading, before the next heading.
        if let (Some(s), Some(pos)) = (start, texts.iter().position(|t| *t == name)) {
            let next_heading = REGIONS.iter().filter_map(|(_, r)| texts.iter().position(|t| t == r)).filter(|&p| p > s).min().unwrap_or(usize::MAX);
            if pos < s || pos > next_heading {
                continue;
            }
        }
        return Some((b.id, name.to_string()));
    }
    None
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
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[]), Some((12, "Trielta Crags".to_string())));
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &["Trielta Crags".to_string()]), Some((13, "Rosymorn Monastery".to_string())));
        assert_eq!(choose(&screen, Some("Wilderness"), &["Overgrown Ruins".to_string(), "Roadside Cliffs".to_string()]), None);
        assert_eq!(named(&screen, "Roadside Cliffs"), Some((11, "Roadside Cliffs".to_string())), "a named one, whatever the region");
        assert_eq!(named(&screen, "Blighted Village"), None);
    }
}
