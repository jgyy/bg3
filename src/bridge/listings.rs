//! Many listings at once: who stands about each of forty doors, what lies in each of forty packs.
//!
//! The game ends a listing a frame or two after it is asked for. Asked one after another, each waited for the one before,
//! and a count of the camp's supplies stood the party four seconds; asked all in one request they end together.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{Bridge, BridgeError, Event};

/// How long many listings asked for together are waited for (what has not ended by then is listed alone when it is wanted).
const WAIT: Duration = Duration::from_secs(2);
/// How often their entries are read meanwhile.
const POLL: Duration = Duration::from_millis(2);
/// How many are asked for in one request (each entry is an event of the game: its log keeps some hundred thousand).
const AT_ONCE: usize = 60;
/// How long what they found holds for whoever asks for the same listing.
const HOLDS: Duration = Duration::from_millis(1500);

/// The listings made ahead, by their call and its arguments: when each was made, and what it found.
pub(super) type Ready = std::sync::Arc<std::sync::Mutex<HashMap<String, (Instant, Vec<String>)>>>;

/// The party's members, as last told by [`Bridge::set_household`].
pub(super) type Household = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

/// What the key of a listing is: its call and its arguments.
pub(super) fn key(call: &str, args: &[Value]) -> String {
    format!("{call} {}", Value::from(args.to_vec()))
}

/// Listings under way together: what each has found so far, and whether it has ended.
#[derive(Debug)]
struct Together {
    /// what the tags of their entries begin with, the listing's number after it
    tag: String,
    /// each listing's entries, and whether it is over
    found: Vec<(Vec<String>, bool)>,
}

impl Together {
    /// The event that ends the listing `i`.
    fn done(&self, i: usize) -> String {
        format!("{}{i}_done", self.tag)
    }

    /// Reads their entries and their ends out of `events`.
    fn read(&mut self, events: &[Event]) {
        for e in events {
            // (The end may come as the only argument of its event.)
            let Some(rest) = [e.s(1), e.s(0)].into_iter().find_map(|s| s.strip_prefix(self.tag.as_str())) else { continue };
            let (number, ended) = rest.strip_suffix("_done").map_or((rest, false), |number| (number, true));
            let Some(listing) = number.parse::<usize>().ok().and_then(|i| self.found.get_mut(i)) else { continue };
            match ended {
                true => listing.1 = true,
                false if e.name == "EntityEvent" => listing.0.push(e.s(0).to_string()),
                false => {}
            }
        }
    }

    /// Whether all are over.
    fn over(&self) -> bool {
        self.found.iter().all(|(_, ended)| *ended)
    }
}

impl Bridge {
    /// Tells the bridge who is of the party.
    pub fn set_household(&self, members: &[String]) {
        if let Ok(mut household) = self.household.lock() {
            household.clear();
            household.extend_from_slice(members);
        }
    }

    /// The party's members, where `who` is one of them: their packs are listed together. (Nearly every step that looks through
    /// the party's things looked through all four packs, one after the other, a tenth of a second or two each.)
    pub(super) fn housemates(&self, who: &str) -> Vec<String> {
        let household = self.household.lock().map(|h| h.clone()).unwrap_or_default();
        if household.iter().any(|h| h == who) {
            household
        } else {
            Vec::new()
        }
    }

    /// Lists the packs of all of `holders` at once (those listed a moment ago aside): [`Bridge::inventory`] then gives each
    /// out without a wait.
    pub fn inventories_ahead(&self, holders: &[String]) -> Result<(), BridgeError> {
        let wanted: Vec<&String> = holders.iter().filter(|h| self.listed(h).is_none()).collect();
        let args: Vec<Vec<Value>> = wanted.iter().map(|h| vec![json!(h)]).collect();
        for (holder, items) in wanted.iter().zip(self.together("IterateInventory", &args, "packs")?) {
            if let Some(items) = items {
                self.keep_listing(holder, &items);
            }
        }
        Ok(())
    }

    /// Lists the characters within `radius` of each of `places` at once: [`Bridge::characters_around`] then gives each out
    /// without a wait, for a moment.
    pub fn characters_around_ahead(&self, places: &[String], radius: f64) -> Result<(), BridgeError> {
        let args: Vec<Vec<Value>> = places.iter().map(|p| vec![json!(p), json!(radius)]).collect();
        let found = self.together("IterateCharactersAround", &args, "abouts")?;
        if let Ok(mut ready) = self.ready.lock() {
            ready.retain(|_, (at, _)| at.elapsed() < HOLDS);
            for (args, found) in args.iter().zip(found) {
                if let Some(found) = found {
                    ready.insert(key("IterateCharactersAround", args), (Instant::now(), found));
                }
            }
        }
        Ok(())
    }

    /// What the listing `key` found when it was made ahead, if it was, a moment ago.
    pub(super) fn made_ahead(&self, key: &str) -> Option<Vec<String>> {
        let ready = self.ready.lock().ok()?;
        ready.get(key).filter(|(at, _)| at.elapsed() < HOLDS).map(|(_, found)| found.clone())
    }

    /// Makes the listing `call` for each of `all` (its arguments) at once; what each found, None for one the game did not
    /// take or did not end in [`WAIT`]. (One alone is not worth it: it is left to be asked for as it is wanted.)
    fn together(&self, call: &str, all: &[Vec<Value>], what: &str) -> Result<Vec<Option<Vec<String>>>, BridgeError> {
        let mut out = Vec::with_capacity(all.len());
        if all.len() < 2 {
            out.resize(all.len(), None);
            return Ok(out);
        }
        for chunk in all.chunks(AT_ONCE) {
            let mut cursor = self.events(i64::MAX)?.last;
            let mut listings = Together { tag: format!("bg3bot_{what}_{cursor}_"), found: vec![(Vec::new(), false); chunk.len()] };
            let asks: Vec<Value> = chunk
                .iter()
                .enumerate()
                .map(|(i, args)| {
                    let args: Vec<Value> = args.iter().cloned().chain([json!(format!("{}{i}", listings.tag)), json!(listings.done(i))]).collect();
                    json!({ "call": call, "args": args })
                })
                .collect();
            let taken: Vec<bool> = self.batch_anew(&asks)?.iter().map(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).collect();
            for (i, listing) in listings.found.iter_mut().enumerate() {
                listing.1 = !taken.get(i).copied().unwrap_or(false);
            }
            let asked = Instant::now();
            while !listings.over() && asked.elapsed() < WAIT {
                let page = self.events(cursor)?;
                cursor = page.last.max(cursor);
                listings.read(&page.events);
                if !listings.over() {
                    std::thread::sleep(POLL);
                }
            }
            out.extend(listings.found.into_iter().enumerate().map(|(i, (found, ended))| (ended && taken.get(i) == Some(&true)).then_some(found)));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An event of the game's with `args`.
    fn event(args: &[&str]) -> Event {
        Event { name: "EntityEvent".into(), args: args.iter().map(|a| json!(a)).collect(), ..Event::default() }
    }

    #[test]
    fn listings_made_together_are_told_apart() {
        let mut two = Together { tag: "bg3bot_packs_7_".into(), found: vec![(Vec::new(), false); 12] };
        two.read(&[event(&["Apple", "bg3bot_packs_7_1"]), event(&["Sword", "bg3bot_packs_7_11"]), event(&["Pear", "bg3bot_packs_7_1"]), event(&["Rock", "bg3bot_packs_6_1"])]);
        assert_eq!(two.found[1].0, ["Apple", "Pear"]);
        assert_eq!(two.found[11].0, ["Sword"], "eleven is not one");
        assert!(!two.over());
        let ends: Vec<Event> = (0..12).map(|i| event(&["Tav", &two.done(i)])).collect();
        two.read(&ends);
        assert!(two.over());
        assert_eq!(two.found[0].0.len(), 0, "an end is no entry");
    }
}
