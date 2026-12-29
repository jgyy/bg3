//! The druids' hidden vault under the library of the grove (`Act1_DEN_DruidLair.txt`, "Rune puzzle"; bg3.wiki, "Enclave Library"): four runes on pedestals about the statue of a wolf, one of
//! them broken out of its holder. The Rune of the Wolf, the druid Rath's thanks for Halsin, mends it; a rune that is touched stays lit for eighteen seconds (`PUZ_DruidRune.ann`), and is put
//! out by a second touch; with all four lit at once the statue opens onto a spiral stair, down to the spear Sorrow and the druids' notes.
//!
//! The library is nobody's once Halsin is home (its doors stand open, its things have no owner). The rune was carried to the end of five campaigns and never set in.

use super::super::super::*;

/// The Rune of the Wolf.
const WOLF_RUNE: &str = "S_DEN_WolfRune_5880cad0-6df1-4c04-957b-f5f48c120bf4";
/// The holder it is missing from, east of the statue, about (-435, 25).
const HOLDER: &str = "S_DEN_WolfRuneSocket_4c0aec0d-b033-4b66-a11b-6e7e2b6d673d";
/// The four runes in the order of a walk about the statue, the mended one last.
const RUNES: [&str; 4] =
    ["S_DEN_DruidRune_000_685bff66-444c-42d8-a15e-c399501021e0", "S_DEN_DruidRune_001_d18b5b07-60fb-4777-8749-d3f757df478f", "S_DEN_DruidRune_002_44a66167-0875-4da3-bd36-86fa7c79d156", HOLDER];
/// Set once Halsin is back in the grove.
const HALSIN_HOME: Done = Done::Flag("GLO_Halsin_State_Returned_5af86099-47f9-ba69-199a-fe91292a41bd");
/// Set as all four are lit.
const SOLVED: Done = Done::Flag("DEN_DruidLair_State_RunePuzzleSolved_ee9159ea-31ab-46cd-adc0-5602d2a63d2f");
/// Set once the statue has opened, some eight seconds after.
const STAIR_OPEN: Done = Done::Flag("DEN_DruidLair_State_VaultIsOpen_8775e23e-104a-41ac-854e-1f238e0a2d57");
/// The stair down.
const STAIR: &str = "S_DEN_VaultSpiralStairsTeleporter_989b6ab5-29b3-4cec-9d8d-02bfaf3083b1";
/// The spear on the vault's altar, about (180, 82).
const SORROW: &str = "S_DEN_HalsinBlade_482f56bf-66ed-4d9d-8e1f-9f02b32ed2f6";
/// How near the spear the host stands once it is down in the vault.
const IN_VAULT: f64 = 45.0;

/// Back to the grove from the pass for the vault, once, before the way down to the second act: with the rune in the pack, or the holder mended and the runes yet to be lit.
/// (Three tries at the holder failed in the first round of 2026-12-29 for the bot's own mistakes: the pack was not scrolled, then shut as the game opened it.)
pub(crate) const BACK: Objective = Objective {
    optional: true,
    once: true,
    needs: Some(&Done::Both(&HALSIN_HOME, &Done::Both(&Done::Held(WOLF_RUNE), &Done::Unset("DEN_DruidLair_State_RunePuzzleSolved_ee9159ea-31ab-46cd-adc0-5602d2a63d2f")))),
    ..plain("go back to the grove with the wolf's rune", "CRE_Main_A", Goal::Travel("Emerald Grove Environs"), Done::Either(&Done::LeftLevel("CRE_Main_A"), &Done::Lacks(WOLF_RUNE)))
};

/// The vault's steps.
pub(crate) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Both(&HALSIN_HOME, &Done::Held(WOLF_RUNE))),
        ..plain("set the wolf's rune in the empty holder of the druids' library", "WLD_Main_A", Goal::Socket(HOLDER, &[WOLF_RUNE], 1), Done::Either(&Done::Lacks(WOLF_RUNE), &SOLVED))
    },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Both(&HALSIN_HOME, &Done::Both(&Done::Lacks(WOLF_RUNE), &Done::Step("DEN_Conflict", "RathRewarded")))),
        ..plain("light the four runes of the druids' library", "WLD_Main_A", Goal::UseEach(&RUNES), SOLVED)
    },
    Objective {
        optional: true,
        once: true,
        needs: Some(&STAIR_OPEN),
        ..plain("go down the druids' stair to their vault", "WLD_Main_A", Goal::Use(STAIR), Done::Either(&Done::Near(SORROW, IN_VAULT), &Done::Held(SORROW)))
    },
    Objective { optional: true, once: true, needs: Some(&STAIR_OPEN), ..plain("take the spear Sorrow off the vault's altar", "WLD_Main_A", Goal::Take(SORROW), Done::Held(SORROW)) },
];
