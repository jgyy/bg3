//! A ladder the bot has a character use is climbed once. The engine goes on with a story's `Use` of a ladder for as
//! long as nothing clears it, climbing down, up and down again (no walk ordered meanwhile stops it), so the bridge
//! purges the climber's queued orders as its climb begins: the climb under way ends at the other end, and stays done.

use std::sync::Mutex;

use serde_json::Value;

/// The event name the bot gives a climb it orders (`Use(character, item, 1, 1, CLIMB)`).
const CLIMB: &str = "bg3bot_climb";

/// The status the engine gives a character while it climbs.
const CLIMBING: &str = "CLIMBING";

/// How many climbs ordered and not yet begun are kept.
const KEPT: usize = 8;

/// The climbs ordered and not yet begun: climber and ladder, each by its GUID.
static ORDERED: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The GUID a name ends in (`S_Player_Laezel_58a69333-...`), or the name itself.
fn guid(name: &str) -> &str {
    name.get(name.len().saturating_sub(36)..).unwrap_or(name)
}

/// Notes a call the bot makes: a `Use` that is a climb is watched until it begins.
pub fn ordered(call: &str, args: &[Value]) {
    if call != "Use" || args.last().and_then(Value::as_str) != Some(CLIMB) {
        return;
    }
    let (Some(who), Some(item)) = (args.first().and_then(Value::as_str), args.get(1).and_then(Value::as_str)) else { return };
    if let Ok(mut list) = ORDERED.lock() {
        list.retain(|(w, _)| w != guid(who));
        list.push((guid(who).to_string(), guid(item).to_string()));
        if list.len() > KEPT {
            list.remove(0);
        }
    }
}

/// Looks at an event of the engine's: when it tells that a climb ordered has begun, the climber, whose queued orders
/// are then to be purged (once). A use that ends without climbing (a door that leads elsewhere) is forgotten.
pub fn begun(event: &str, args: &[Value]) -> Option<String> {
    let who = args.first()?.as_str()?;
    let status = event == "StatusApplied" && args.get(1).and_then(Value::as_str) == Some(CLIMBING);
    let finished = event == "UseFinished";
    if !status && !finished {
        return None;
    }
    let mut list = ORDERED.lock().ok()?;
    let at = list.iter().position(|(w, item)| w == guid(who) && (status || args.get(1).and_then(Value::as_str).is_some_and(|used| guid(used) == item)))?;
    list.remove(at);
    status.then(|| who.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of an event or a call.
    fn values(list: &[&str]) -> Vec<Value> {
        list.iter().map(|v| Value::from(*v)).collect()
    }

    #[test]
    fn a_climb_ordered_is_purged_once_as_it_begins() {
        let (laz, ladder) = ("58a69333-40bf-8358-1d17-fff240d7fb12", "a8e40469-0efa-4077-b125-47058511202e");
        let named = format!("S_Player_Laezel_{laz}");
        assert_eq!(begun("StatusApplied", &values(&[&named, CLIMBING])), None, "a climb the walk takes by itself");
        ordered("Use", &[Value::from(laz), Value::from(format!("TOOL_Ladder_{ladder}")), Value::from(1), Value::from(1), Value::from(CLIMB)]);
        assert_eq!(begun("StatusApplied", &values(&[&named, "SNEAKING"])), None);
        assert_eq!(begun("StatusApplied", &values(&[&named, CLIMBING])), Some(named.clone()));
        assert_eq!(begun("StatusApplied", &values(&[&named, CLIMBING])), None, "once");
        // A use that is no climb (a door that sets its user down elsewhere) leaves nothing to purge later.
        ordered("Use", &values(&[laz, ladder, "1", "1", CLIMB]));
        assert_eq!(begun("UseFinished", &values(&[&named, ladder])), None);
        assert_eq!(begun("StatusApplied", &values(&[&named, CLIMBING])), None);
    }
}
