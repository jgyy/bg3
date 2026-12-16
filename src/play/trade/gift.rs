//! A gift to somebody who thinks ill of the party.
//!
//! Whoever thinks as ill of the one who speaks to them as [`COLD`] tells (an attitude of -45 or less: things taken under their
//! eyes) says none of what they have to say: the game puts a talk of its own before theirs, with a token of good faith to
//! offer and nothing else. The offer opens the trade's window, and what is given there for nothing mends the attitude, point
//! by point. (Minthara waited in camp with the "!" over her; asked to talk, she gave that talk four times a night, the window
//! was closed each time as one nobody asked for, and the party slept on what she had to tell.)
//!
//! The gift goes the way of a sale ([`mod@super::sale`]): the host's spare things are put in the offer, but not balanced with the
//! other's gold, and the game's "Donate these items?" is answered yes.

use super::{sale, Stage, LOG};
use crate::bridge::osi::guid;
use crate::bridge::ui::Node;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Goal;
use crate::play::{pack, Player, Step};

/// What the talk of one who thinks ill of the party is called.
const COLD: &str = "Default_Hostile";
/// How much the gift is to be worth, in gold (the more levels the party has, the more a point of attitude costs: some ten gold
/// each by now; one point is enough to be spoken to, a few more keep it so, and Minthara joins nobody she thinks little of).
pub(super) const ENOUGH: i64 = 400;

/// Begins a gift in the trade's window that has just come up, where it came of a talk with one of the camp, or one the story
/// sends the party to, who thinks ill of the party: whether it was begun (there is something to give).
pub(super) fn begin(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let cold = player.state.dialogs.values().any(|d| d.contains(COLD));
    let wanted = player.state.in_camp(host) || player.story.current().is_some_and(|o| matches!(o.goal, Goal::Talk(_)));
    if !cold || !wanted || player.trade.stage != Stage::Idle {
        return Ok(false);
    }
    let (junk, worth) = pack::for_sale(player, host)?;
    if junk.is_empty() && pack::from_the_chest(player, host, ENOUGH)? > 0 {
        // (Offered when they are spoken to next: what was taken out comes into the pack with the story's next step.)
        return Ok(false);
    }
    if junk.is_empty() {
        log_info!(LOG, "somebody who thinks ill of the party would take a gift, and {host} has nothing to spare");
        return Ok(false);
    }
    log_info!(LOG, "somebody who thinks ill of the party is given some of the {} things {host} has no use for (worth {worth} gold)", junk.len());
    player.trade.selling = junk.iter().map(|item| guid(item).to_string()).collect();
    player.trade.offer = sale::Offer::default();
    player.trade.gift = true;
    player.trade.with = Some("the one who thinks ill of the party".into());
    player.trade.stage = Stage::Offering(0);
    Ok(true)
}

/// The gift was handed over, once the offer is empty again: the window is closed. The step, or None while it is still there.
pub(super) fn given(player: &mut Player, window: &Node) -> Option<Step> {
    let left = window.named("PlayerBarterOffer").and_then(|o| o.count).unwrap_or(0);
    if left > 0 {
        return None;
    }
    log_info!(LOG, "the gift is given: they may be spoken to again");
    player.trade.gift = false;
    player.trade.with = None;
    player.trade.selling.clear();
    player.trade.counted = None;
    player.trade.stage = Stage::Closing(None);
    Some(Step::Acted("gave a gift".into()))
}
