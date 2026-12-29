//! The keepers of the shops are nobody's foes: a fight that one of them is in on the other side came about by a mishap of the party's, and is taken back.
//!
//! Derryth of the Bonecloaks was wronged by a cloud of fog, held for a foe, and dead by the end of the wizard's turn; the party then asked the body to trade (2026-12-26). A player who had done
//! so would load the last save.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{shops, LOG};
use crate::bridge::BridgeError;
use crate::log_warning;
use crate::play::{combat, Player, Step};

/// How often the foes of a fight are looked over for a shop's keeper.
const LOOK: Duration = Duration::from_secs(3);
/// How many times a fight with the same keeper is taken back.
const TAKEN_BACK: u32 = 3;

/// What is remembered of the fights with the shops' keepers.
#[derive(Debug, Clone, Default)]
pub(super) struct Peace {
    /// when the foes of the fight under way were looked over last
    looked: Option<Instant>,
    /// how many times a fight with each was taken back
    times: BTreeMap<String, u32>,
}

impl Player {
    /// Has a fight against a shop's keeper undone by loading the last save. The step; None where there is none.
    pub(in crate::play) fn never_fight_a_keeper(&mut self) -> Result<Option<Step>, BridgeError> {
        if !self.state.in_combat() {
            self.trade.peace.looked = None;
            return Ok(None);
        }
        if self.cheat.on || self.reload || self.trade.peace.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return Ok(None);
        }
        self.trade.peace.looked = Some(Instant::now());
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(None) };
        let Some(keeper) = combat::against(self, &host)?.into_iter().find(|foe| shops::peaceful(foe)) else { return Ok(None) };
        // (One a lost roll led to stands, as all the dice decide does.)
        if crate::play::dialog::fate::decided(self) {
            return Ok(None);
        }
        let times = self.trade.peace.times.entry(keeper.clone()).or_default();
        *times += 1;
        if *times > TAKEN_BACK {
            return Ok(None);
        }
        log_warning!(LOG, "{keeper}, who keeps a shop, is in a fight with the party: the last save is loaded (time {times})");
        self.reload = true;
        Ok(Some(Step::Acted("a fight with a shop's keeper is taken back".into())))
    }
}
