//! The things of a level that go by other ids in the game than in its files. A level is put together from sub-levels, and what stands in some of these gets an id of its
//! own as the sub-level is set in place: each hexadecimal digit of the id in the files, and of the id of the sub-level's place, added up without a carry.
//!
//! The walkthrough, the map and the lists of treasure know things by the files' ids, so the bridge says each one's true id to the game and hears it back as the files'
//! (the portal out of the djinni's jungle and the chest with Nyrulna "were nowhere", and Lae'zel stood in the jungle for five minutes, 2026-12-27).

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde_json::{json, Value};

use super::{Bridge, BridgeError};
use crate::log_info;
use crate::logging::Logger;

/// This module's logger.
static LOG: Logger = Logger::new("bg3bot.bridge");
/// How many characters an id has.
const LONG: usize = 36;
/// Where its dashes stand.
const DASHES: [usize; 4] = [8, 13, 18, 23];
/// How many things of a sub-level are asked after to tell whether it goes by the files' ids.
const SAMPLE: usize = 8;

/// An id as its characters.
type Id = [u8; LONG];

/// The ids that differ: the game's by the files', and the other way round.
#[derive(Debug, Default)]
pub(super) struct Names {
    /// the game's id of each, by the files' id
    live: HashMap<Id, Id>,
    /// the files' id of each, by the game's
    filed: HashMap<Id, Id>,
}

/// The ids that differ in the level played.
pub(super) type Renamed = Arc<RwLock<Names>>;

/// The id a thing filed as `thing` goes by in the sub-level set in place as `place`: digit by digit, added up without a carry. None where either is no id.
fn placed(thing: &str, place: &str) -> Option<String> {
    if thing.len() != LONG || place.len() != LONG {
        return None;
    }
    thing.chars().zip(place.chars()).map(|(a, b)| if a == '-' && b == '-' { Some('-') } else { char::from_digit((a.to_digit(16)? + b.to_digit(16)?) % 16, 16) }).collect()
}

/// Puts `names`' other id in the place of each id in `text` it has one for.
fn turn(text: &mut [u8], names: &HashMap<Id, Id>) {
    let mut at = DASHES[0];
    while at + LONG - DASHES[0] <= text.len() {
        let start = at - DASHES[0];
        if text[at] == b'-' && DASHES.iter().all(|dash| text[start + dash] == b'-') {
            let id: Option<Id> = text[start..start + LONG].try_into().ok();
            if let Some(other) = id.and_then(|id| names.get(&id)) {
                text[start..start + LONG].copy_from_slice(other);
                at += LONG;
                continue;
            }
        }
        at += 1;
    }
}

impl Bridge {
    /// `body` as the game is to hear it: every id the one it goes by there. None where nothing changes.
    pub(super) fn as_live(&self, body: &[u8]) -> Option<Vec<u8>> {
        let names = self.renamed.read().ok().filter(|names| !names.live.is_empty())?;
        let mut said = body.to_vec();
        turn(&mut said, &names.live);
        Some(said)
    }

    /// Puts the files' ids into what the game answered.
    pub(super) fn as_filed(&self, answer: &mut [u8]) {
        if let Some(names) = self.renamed.read().ok().filter(|names| !names.filed.is_empty()) {
            turn(answer, &names.filed);
        }
    }

    /// Learns which things of the level played go by other ids than in its files: `parts` are the things (name and id) of each of its sub-levels, `places` the ids
    /// of the places sub-levels are set in.
    pub(crate) fn learn_ids(&self, parts: &[Vec<String>], places: &[String]) -> Result<(), BridgeError> {
        if let Ok(mut names) = self.renamed.write() {
            *names = Names::default();
        }
        let mut found = Names::default();
        for part in parts {
            let sample: Vec<&String> = part.iter().step_by((part.len() / SAMPLE).max(1)).take(SAMPLE).collect();
            if sample.is_empty() || self.there(&sample)?.contains(&true) {
                continue;
            }
            // (Tried with what was asked after: which of the places is this sub-level's.)
            let tried: Vec<(&String, String)> = places.iter().flat_map(|place| sample.iter().filter_map(move |thing| Some((place, in_place(thing, place)?)))).collect();
            let there = self.there(&tried.iter().map(|(_, thing)| thing).collect::<Vec<_>>())?;
            let Some(place) = tried.iter().zip(there).find(|(_, there)| *there).map(|((place, _), _)| *place) else { continue };
            for thing in part {
                let filed = thing.get(thing.len().saturating_sub(LONG)..).unwrap_or_default();
                let live = placed(filed, place).unwrap_or_default();
                if let (Ok(filed), Ok(live)) = (Id::try_from(filed.as_bytes()), Id::try_from(live.as_bytes())) {
                    found.live.insert(filed, live);
                    found.filed.insert(live, filed);
                }
            }
        }
        if !found.live.is_empty() {
            log_info!(LOG, "{} things of the level go by other ids in the game than in its files", found.live.len());
        }
        self.forget_ahead();
        if let Ok(mut names) = self.renamed.write() {
            *names = found;
        }
        Ok(())
    }

    /// Whether each of `things` is in the game.
    fn there(&self, things: &[&String]) -> Result<Vec<bool>, BridgeError> {
        let asked: Vec<Value> = things.iter().map(|thing| json!({ "query": "Exists", "args": [thing, null] })).collect();
        let is = |answer: &Value| answer.get("args").and_then(|args| args.get(1)).and_then(Value::as_i64) == Some(1);
        Ok(self.batch(&asked)?.iter().map(is).collect())
    }
}

/// The name and id of `thing` in the sub-level set in place as `place`.
fn in_place(thing: &str, place: &str) -> Option<String> {
    let at = thing.len().checked_sub(LONG)?;
    Some(format!("{}{}", thing.get(..at)?, placed(thing.get(at..)?, place)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The place of the jungle of Chult in Rivington's level.
    const JUNGLE: &str = "39fb5732-a920-4192-aad8-8cdb5ef49739";
    /// The portal out of it, as its file has it.
    const PORTAL: &str = "S_WYR_Jungle_Portal_21b6cd38-39b9-4369-9838-c0e4e5e7acce";
    /// The same as the game has it.
    const LIVE: &str = "S_WYR_Jungle_Portal_5aa1146a-d2d9-84fb-3200-4cbf33db33f7";

    #[test]
    fn a_thing_s_id_is_added_to_its_place_s() {
        assert_eq!(placed("71b0c467-f08a-497f-a810-448aa245eb2f", JUNGLE).unwrap(), "aaab1b99-99aa-8a01-42e8-c055f0397258", "the skeleton by the ladder, as seen live");
        assert_eq!(in_place(PORTAL, JUNGLE).unwrap(), LIVE);
        assert_eq!(placed("no id", JUNGLE), None);
    }

    #[test]
    fn what_is_said_and_heard_is_put_into_the_other_s_words() {
        let bridge = Bridge::new(1);
        assert_eq!(bridge.as_live(b"[]"), None, "nothing goes by another id");
        let id = |thing: &str| Id::try_from(&thing.as_bytes()[thing.len() - LONG..]).unwrap();
        if let Ok(mut names) = bridge.renamed.write() {
            names.live.insert(id(PORTAL), id(LIVE));
            names.filed.insert(id(LIVE), id(PORTAL));
        }
        let asked = format!("[\"S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12\",\"{PORTAL}\",\"{PORTAL}\"]");
        let said = bridge.as_live(asked.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(said.clone()).unwrap(), asked.replace(PORTAL, LIVE));
        let mut heard = said;
        bridge.as_filed(&mut heard);
        assert_eq!(String::from_utf8(heard).unwrap(), asked);
        let mut short = b"a-b".to_vec();
        bridge.as_filed(&mut short);
        assert_eq!(short, b"a-b");
    }
}
