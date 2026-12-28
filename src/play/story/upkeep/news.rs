//! What somebody in the camp is owed word of, and is told by the party of its own accord when it is there for the night.

use super::super::walkthrough::allies;
use super::super::{travel, NULL_GUID, TALK_NEAR};
use super::{CAMP, LOG, TALK_AT_MOST, WALKS_UP};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// News owed to somebody of the camp: who, the flag that makes it due, and the flag that says it was told (Arabella is owed
/// word of her parents, found dead in the House of Healing; Dame Aylin of the wizard who hunts her; the duke of the wyrm's fall, the
/// first two without a "!" over them).
const NEWS: [(&str, &str, &str); 4] = [
    (
        "S_DEN_SnakeKid_02257c1c-bbec-4ae3-9bcb-31c75a0a982f",
        "TWN_ArabellasPowers_State_RecognisedParents_305b596e-fa8f-3c70-759d-47ce7648d074",
        "TWN_ArabellasPowers_State_ToldParentsDead_cc1a3765-9334-cb88-602f-49ca052de39c",
    ),
    // (And Withers' talk with her, a night after: her quest ends with it.)
    (
        "S_DEN_SnakeKid_02257c1c-bbec-4ae3-9bcb-31c75a0a982f",
        "TWN_ArabellasPowers_State_ToldParentsDead_cc1a3765-9334-cb88-602f-49ca052de39c",
        "CAMP_ArabellaAtCamp_State_JergalSceneDone_28bd7736-306f-49a8-9e4b-3473673aa1e6",
    ),
    (allies::AYLIN, allies::AYLIN_DUE, allies::AYLIN_KNOWS),
    (allies::RAVENGARD, allies::ANSUR_FELL, allies::DUKE_TOLD),
];

/// Walks up to whoever in camp is owed news that is due and not yet told, and talks to them; the step, or None when nothing is
/// owed (or they are not in camp, or the walk up to them leads nowhere: left for this night).
pub(super) fn tell(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    for (who, due, told) in NEWS.into_iter().chain(crate::play::story::walkthrough::urge::courted(player, host)?) {
        if player.story.upkeep.talked.iter().any(|t| t == who) || !player.bridge.flag(due, NULL_GUID)? || player.bridge.flag(told, NULL_GUID)? {
            continue;
        }
        if player.bridge.distance(host, who)?.is_none_or(|d| d >= CAMP) {
            continue;
        }
        if !travel::walk_up(player, host, who, TALK_NEAR, TALK_AT_MOST, "the camp's night")? {
            player.story.upkeep.walked_up += 1;
            if player.story.upkeep.walked_up <= WALKS_UP {
                return Ok(Some(Step::Acted(format!("walking up to {who} with news"))));
            }
        }
        player.story.upkeep.walked_up = 0;
        player.story.upkeep.talked.push(who.to_string());
        log_info!(LOG, "{who} is owed news: talking");
        player.bridge.talk(who, host)?;
        return Ok(Some(Step::Acted(format!("told {who} the news"))));
    }
    Ok(None)
}
