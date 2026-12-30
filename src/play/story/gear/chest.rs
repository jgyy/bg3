//! The camp's chest: the party's hoard, which it dresses and arms itself from while it is in its camp.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{arms, gifts_known, numbers, stat_names, step, wear, wearable_by_name, Gear, LOG};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::{party, travel, walkthrough};
use crate::play::{Player, Step};

/// How long what the camp's chest was seen to hold is taken to lie in it.
const HOARD_AGE: Duration = Duration::from_secs(180);

/// How near the camp's chest the host walks to take things out of it, from how far it does where no walk leads nearer, and how far off a chest is the one of another camp, in metres.
const BY: (f64, f64, f64) = (2.5, 5.0, 80.0);
/// How long the walk up to it may take.
const WALK: Duration = Duration::from_secs(12);

/// Whether `host` stands by the camp's chest: what lies in it is out of reach otherwise. (Dressed and armed out of it from anywhere in the camp, which no player's hand can do, 2026-12-29. The
/// chest the bot knows may be the one of the camp before, which holds the same things: from another camp nothing can be told of where its own stands.)
pub(crate) fn by_the_chest(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(chest) = player.pack.chest.clone().filter(|_| player.state.in_camp(host)) else { return Ok(false) };
    Ok(player.bridge.distance(host, &chest)?.is_none_or(|d| d <= BY.1 || d > BY.2))
}

/// Has `host` walk up to the camp's chest: the step on the way, None once it stands by it (or no walk leads there in time).
fn up_to_it(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(chest) = player.pack.chest.clone().filter(|_| player.state.in_camp(host)) else { return Ok(None) };
    if by_the_chest(player, host)? || player.story.gear.to_chest.get_or_insert_with(Instant::now).elapsed() >= WALK {
        return Ok(None);
    }
    Ok((!travel::walk_up(player, host, &chest, BY.0, BY.1, "the camp's chest")?).then(|| Step::Acted("walking up to the camp's chest".into())))
}

/// What lies in the camp's chest to wear and to fight with, each with its name in the data: nothing out of camp, where nobody has a
/// hand in it, away from it ([`by_the_chest`]), or where the chest is not known yet.
pub(super) fn hoard(player: &mut Player, host: &str) -> Result<Vec<(String, String)>, BridgeError> {
    if !by_the_chest(player, host)? {
        return Ok(Vec::new());
    }
    let Some(chest) = player.pack.chest.clone() else { return Ok(Vec::new()) };
    if let Some((at, held)) = &player.story.gear.hoard {
        if at.elapsed() < HOARD_AGE {
            return Ok(held.clone());
        }
    }
    let gifts = gifts_known(player);
    let items = player.bridge.inventory(&chest)?;
    let stats_of = stat_names(player, &items)?;
    let total = items.len();
    let held: Vec<(String, String)> = items
        .into_iter()
        .zip(stats_of)
        .filter_map(|(item, stat)| stat.map(|stat| (item, stat)))
        .filter(|(item, stat)| gifts.contains_key(stat) && wearable_by_name(item) && wearable_by_name(stat) && !walkthrough::needed(item))
        .collect();
    log_info!(LOG, "the camp's chest holds {total} things, {} of them to wear or to fight with", held.len());
    player.story.gear.seen_through = Some((party(player)?, total));
    player.story.gear.hoard = Some((Instant::now(), held.clone()));
    Ok(held)
}

/// What was taken out of the camp's chest is no longer in it.
pub(super) fn take_out(player: &mut Player, item: &str) {
    if let Some((_, held)) = &mut player.story.gear.hoard {
        held.retain(|(i, _)| i != item);
    }
}

/// How often the party is looked over in one stay in camp at most.
const DRESSINGS: u32 = 24;

/// In camp, dresses and arms whoever is of the party from all the party has, the camp's chest too: once when it comes there, and again
/// whenever another joined it. The step, or None when everybody has the best there is for them. (Which chest is the camp's is learnt
/// by what is sent there: one thing nobody wears, as a player sends it.)
pub(in crate::play::story) fn in_camp(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.pack.chest.is_none() {
        if let Some(sent) = player.story.gear.sent.take() {
            crate::play::pack::learn_chest(player, &sent)?;
        } else {
            let carried = player.bridge.inventory(host)?;
            let (in_use, wearable) = (numbers(player, "IsEquipped", &carried)?, numbers(player, "IsEquipable", &carried)?);
            let spare = carried.into_iter().enumerate().find(|(i, item)| in_use[*i] != Some(1) && wearable[*i] == Some(1) && !walkthrough::needed(item) && !item.contains("UNI_"));
            if let Some((_, item)) = spare {
                player.bridge.call("SendToCampChest", &[json!(item), json!(host)])?;
                player.story.gear.sent = Some(item);
                return Ok(Some(Step::Acted("sent a thing to the camp's chest".into())));
            }
        }
    }
    let members = party(player)?;
    // (Nothing came to it and nobody to the party since it was last looked through: no walk to it.)
    let new = |player: &mut Player| -> Result<bool, BridgeError> {
        let Some(chest) = player.pack.chest.clone() else { return Ok(true) };
        Ok(player.story.gear.seen_through.as_ref() != Some(&(members.clone(), player.bridge.inventory(&chest)?.len())))
    };
    if player.story.gear.dressed.0 != members && player.story.gear.dressed.1 < DRESSINGS && new(player)? {
        if let Some(step) = up_to_it(player, host)? {
            return Ok(Some(step));
        }
    }
    let at_hand = by_the_chest(player, host)?;
    // (A weapon the monastery's stands wait for, sent here before it was kept in the packs, is taken out again.)
    if let Some(chest) = player.pack.chest.clone().filter(|_| at_hand) {
        for kind in crate::play::trade::arms_wanted(player)? {
            if super::kind_held(player, kind)?.is_none() {
                if let Some(item) = player.bridge.inventory(&chest)?.into_iter().find(|item| item.contains(kind)) {
                    log_info!(LOG, "{item} is taken out of the camp's chest for the monastery's stands");
                    player.bridge.call("ToInventory", &[json!(item), json!(host), json!(1), json!(0), json!(0)])?;
                    super::kinds_anew(player);
                    return Ok(Some(Step::Acted("took a weapon for the monastery's stands out of the camp's chest".into())));
                }
            }
        }
    }
    // (So are the smokepowder bombs, every one, while the cave-in over Nere stands: it takes two, one laid to warn the gnomes off and one thrown.)
    if let Some(chest) = player.pack.chest.clone().filter(|_| at_hand) {
        if super::super::bombs_owed(player)? {
            if let Some(item) = player.bridge.inventory(&chest)?.into_iter().find(|item| item.contains(super::super::BOMB_KIND)) {
                log_info!(LOG, "{item} is taken out of the camp's chest for the cave-in over Nere");
                player.bridge.call("ToInventory", &[json!(item), json!(host), json!(8), json!(0), json!(0)])?;
                return Ok(Some(Step::Acted("took a bomb for the cave-in out of the camp's chest".into())));
            }
        }
    }
    if player.story.gear.dressed.0 != members {
        if player.story.gear.dressed.1 >= DRESSINGS {
            return Ok(None);
        }
        player.story.gear.anew();
        player.story.gear.dressed = (members, player.story.gear.dressed.1 + 1);
    }
    for pass in [arms, wear, step] {
        if let Some(step) = pass(player, host)? {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

impl Gear {
    /// The party is out of its camp: the next time it comes there everybody is looked over once more.
    fn left_camp(&mut self) {
        self.to_chest = None;
        if self.dressed.1 > 0 {
            self.dressed = (Vec::new(), 0);
            self.hoard = None;
        }
    }
}

impl crate::play::story::Story {
    /// Notes whether the party is `in_camp` now. The time it spends there is not held against the objective pursued: a night there took up the minute a dead foe's body is searched for, and
    /// the dragon Ansur was given up the moment a hand was laid on his bones, which rose ten seconds after (2026-12-26).
    pub(in crate::play::story) fn camped(&mut self, in_camp: bool) {
        if in_camp {
            self.gear.camped.get_or_insert_with(Instant::now);
            return;
        }
        self.gear.left_camp();
        // (And what was chosen there is chosen again outside, whatever the bot was at as it began there: started in the middle of a talk by the fire, it led the party 360 m to the goblins'
        // temple, the teahouse on its list 60 m away, 2026-12-26.)
        self.explore.nearness.afresh |= self.gear.camped.is_some();
        if self.gear.camped.is_some() {
            self.roster_of.visit_for = None;
        }
        if let (Some(came), Some((_, since))) = (self.gear.camped.take(), self.current.as_mut()) {
            *since += came.max(*since).elapsed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::Story;

    #[test]
    fn what_was_chosen_in_the_camp_is_chosen_again_outside() {
        let mut story = Story::default();
        story.camped(false);
        assert!(!story.explore.nearness.afresh, "never in the camp");
        story.roster_of.visit_for = Some("bring Jaheira home to her children");
        story.camped(false);
        assert!(story.roster_of.visit_for.is_some(), "still on its way there");
        story.camped(true);
        assert!(!story.explore.nearness.afresh && story.roster_of.visit_for.is_some());
        story.camped(false);
        assert!(story.explore.nearness.afresh && story.roster_of.visit_for.is_none());
    }

    #[test]
    fn a_night_in_camp_is_not_held_against_the_objective() {
        let ago = |s: u64| Instant::now().checked_sub(Duration::from_secs(s)).unwrap();
        let mut story = Story { current: Some(("wake and beat Ansur", ago(90))), ..Story::default() };
        story.gear.camped = Some(ago(70));
        story.camped(true);
        assert!(story.current.unwrap().1.elapsed() >= Duration::from_secs(90), "in camp still");
        story.camped(false);
        let since = story.current.unwrap().1.elapsed().as_secs();
        assert!((19..=21).contains(&since) && story.gear.camped.is_none(), "{since}");
        // (Taken up in camp: nothing of it was spent on the objective.)
        story.current = Some(("hear what Wyll will be", ago(10)));
        story.gear.camped = Some(ago(70));
        story.camped(false);
        assert!(story.current.unwrap().1.elapsed().as_secs() <= 1);
    }
}
