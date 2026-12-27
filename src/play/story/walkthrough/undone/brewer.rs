//! Thisobald Thorm, the brewer of The Waning Moon in Reithwin (Act2_TWN_Distillery.txt): the last of the Thorms of the town, who had no step of his own and fell, if at all, to the hunts over the
//! land at the end of it. He drinks with whoever comes to his bar: three cups borne and three tales well told and he bursts of his own brew (the experience is that of his fall), else he and his
//! drowned fight. Gone to with the ledger that lies behind his bar, for the level the prison and the Shadowfell ask ("getting closer to level 8", the user, 2026-12-27).

use super::super::{plain, Done, Goal, Objective};

/// Thisobald Thorm.
const BREWER: &str = "S_TWN_Distillery_Brewer_4d9e3db3-9a78-4f4b-8101-1dd73c0f3be5";
/// He is done with: he drank himself to death, or was struck down.
const OVER: Done = Done::Either(&Done::Flag("TWN_Distillery_State_PeacefulResolution_ef40ccf6-a7d7-4fde-8fcf-82b947c29a44"), &Done::Dead(BREWER));

/// The drinking with him: the cups drunk, not feigned (the bear's own constitution, not a sleight of hand), and the tales that are true of the party.
pub(crate) const DRINKS: Objective = Objective {
    optional: true,
    guided: true,
    prefer: &[
        "pick up the tankard",
        "drink with the brewer",
        "do as he says. drink",
        "steel yourself and drink",
        "steady your body",
        "channel your focus",
        "chug",
        "again! drink",
        "slayed a hideous",
        "winged imps",
        "mind flayer vessel",
        "daunting phase spider",
        "who placed the curse",
        "how did you become",
        "how do the thorms",
        "about ketheric",
        "what in all nine hells",
    ],
    avoid: &["attack", "i will not", "refuse to tell", "already drank", "mime", "pretend to", "hold it in your mouth", "spit out", "massacred", "ancient beast"],
    focus: &["S_TWN_Distillery_Brewer_Zombie", BREWER],
    ..plain("drink with the brewer of The Waning Moon", "SCL_Main_A", Goal::Talk(BREWER), OVER)
};
