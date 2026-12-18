//! The traders of each round of the shops ([`super::tour`]), by where the story brings the party past them: each list is a round of its
//! own, made while its traders are still to be had (the goblins' sell until their leaders are struck at, the tieflings' until they take
//! the road, the towers' until the towers turn on the party).
//!
//! From the game's trade tables and bg3.wiki (2026-12-18; `probes/audit/vendors.md` in the bot's state directory has every trader of the
//! three acts, what each sells and when each is lost). Many of them bear no trader's tag, and none of those was ever found by the
//! look-out for traders that the camp's larder is filled by: they are named here.

/// Grat, the goblin camp's trader in its yard: gone once the camp is fought.
const GRAT: &str = "S_GOB_Festivities_Trader_3c9f9d17-835c-46bf-929d-240e3b4adb55";
/// Roah Moonglow, in the goblins' sanctum: she runs for good the moment the camp's alarm is raised, and sells at Moonrise if she lived.
const ROAH: &str = "S_GOB_Quartermaster_646936f3-8d8d-484e-9361-cd1ed484c615";
/// Dammon, the tieflings' smith: at the grove, then at Last Light, then in the Lower City.
const DAMMON: &str = "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79";
/// Arron, the grove's druid trader (he stays when the tieflings leave).
const ARRON: &str = "S_DEN_ServantPlight_005_13db744d-8a48-4131-8801-fd5fc289fdf6";
/// Auntie Ethel, while she keeps her stall in the grove: three elixirs of hill giant strength at every restock.
const ETHEL: &str = "S_HAG_Hag_c457d064-83fb-4ec6-b74d-1f30dfafd12d";
/// Okta, at the tieflings' cooking pot: food.
const OKTA: &str = "S_DEN_Tiefling_FoodTrader_001_1b35671b-e5d7-4943-bbd0-4c816b69b7cb";
/// Mattis, the tiefling boy with the rings: at the grove, at Last Light, in Rivington.
const MATTIS: &str = "S_DEN_PickpocketTrader_e1fda08b-45d4-41db-84b5-20e9931ba5af";
/// Blurg of the Society of Brilliance, with the myconids.
const BLURG: &str = "S_GLO_SocietyOfBrilliance_Hobgoblin_db424bf6-81ad-463d-8974-f73f1df5af09";
/// Derryth Bonecloak, with the myconids; in the Lower City later.
const DERRYTH: &str = "S_GLO_Derryth_2b537d2a-14c8-43b3-ab71-d537c925a2a7";
/// Omeluum, beside Blurg: it trades once its mushrooms are brought.
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// Brem, in the Zhentarim's hideout.
const BREM: &str = "S_PLA_ZhentDungeon_Zhent03_8f63a70b-93e1-4841-8dea-b1f1542fd3c1";
/// Corsair Greymon, who sells at Grymforge's dock once his raft has landed.
const GREYMON: &str = "S_UND_DuergarRaftCaptain_473ae3b0-d8e9-428d-9129-bbffe449b8ec";
/// Stonemason Kith, at Grymforge.
const KITH: &str = "S_UND_DuergarRebelMason_01_d09aecce-fad1-4aa8-9c40-c370a0ac8835";
/// Lady Esther, on the trail to the monastery.
const ESTHER: &str = "S_GLO_Expeditioner_5f4048ba-72ef-43c2-9528-1c9a12f3f82f";
/// A'jak'nir Jeera, the crèche's quartermistress: lost when the crèche turns on the party.
const JEERA: &str = "S_CRE_Quartermistress_ffb0ec61-5739-4b34-8d27-e61b1f4500ad";
/// Quartermaster Talli, at Last Light.
const TALLI: &str = "S_HAV_HavenOutcasts_HarperQuartermaster_f769815c-d437-4a45-9ae4-aebd53ec8f7c";
/// Barcus Wroot: at Last Light once the towers' prisoners are free.
const BARCUS: &str = "S_FOR_UnfortunateGnome_6e45a00b-bad2-40bb-9403-147b9e92d976";
/// Lann Tarv, the bugbear who sells in Moonrise Towers.
const LANN_TARV: &str = "S_MOO_BugBearVendor_8cb1cace-ef98-4387-8b76-2e8efc5cfe89";
/// Araj Oblodra, the drow alchemist of Moonrise Towers.
const ARAJ: &str = "S_MOO_InfernalVendor_511c9413-25fe-449c-a81d-4b09bc20745a";

/// Volo, once he has been seen out of the goblins' cage: he sells in the party's camp (the ring that blesses whoever its wearer heals).
const VOLO: &str = "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa";

/// The party's own camp: who of its guests sells.
pub(crate) const CAMP: &[&str] = &[VOLO, BARCUS];
/// The goblin camp's yard, while the camp lets the party walk about.
pub(crate) const GOBLIN_YARD: &[&str] = &[GRAT];
/// The goblins' sanctum, before its leaders are struck at.
pub(crate) const SANCTUM: &[&str] = &[ROAH];
/// The Emerald Grove, before the tieflings take the road.
pub(crate) const GROVE: &[&str] = &[DAMMON, ARRON, ETHEL, OKTA, MATTIS];
/// The grove's traders worth a second call before the goblin camp, with Karlach along and the wild country's gold: the smith,
/// the halfling and the hag. (Not the boy with the rings: a trade shut at his stall sends a child for the buyer's pockets.)
pub(crate) const GROVE_AGAIN: &[&str] = &[DAMMON, ARRON, ETHEL];
/// The myconids' colony in the Underdark.
pub(crate) const MYCONIDS: &[&str] = &[BLURG, DERRYTH, OMELUUM];
/// The Zhentarim's hideout.
pub(crate) const ZHENTARIM: &[&str] = &[BREM];
/// Grymforge, while the duergar are at peace with the party.
pub(crate) const GRYMFORGE: &[&str] = &[GREYMON, KITH];
/// The mountain pass and the githyanki crèche, before the inquisitor is met.
pub(crate) const CRECHE: &[&str] = &[ESTHER, JEERA];
/// Last Light Inn.
pub(crate) const LAST_LIGHT: &[&str] = &[TALLI, DAMMON, MATTIS, BARCUS];
/// Moonrise Towers, while the party walks them as one of the cult's own.
pub(crate) const MOONRISE: &[&str] = &[LANN_TARV, ARAJ, ROAH];
/// Rivington and Wyrm's Crossing: Danthelon's Dancing Axe, the githyanki armourer in the barn, the circus's trader, the alchemist on
/// the bridge.
pub(crate) const RIVINGTON: &[&str] = &[
    "S_WYR_Danthelon_3570c049-effb-4839-aaae-c628b5d01456",
    "S_WYR_Rivington_ArmoryShopkeeper_b0caa965-537c-4d10-a672-4943825b73ea",
    "S_WYR_Circus_Merchant_60e4431d-dee5-4af4-a05e-65896ec64f2f",
    "S_WYR_Bridge_AlchemyMerchant_208167c3-e4ea-4308-b232-97236b1738ec",
    MATTIS,
];
/// The Lower City: what the party fights with, wears and drinks.
pub(crate) const LOWER_CITY: &[&str] = &[
    // (The Stormshore Tabernacle: healing potions, elixirs, scrolls to raise the dead, The Reviving Hands.)
    "S_LOW_TempleGuardian_32ec6ad3-c085-4fc5-943b-e2e3a05d9f2b",
    // (Dammon's forge.)
    DAMMON,
    "S_LOW_SteepsTrader_Armor_dc7d1866-a206-4029-81a4-ad18ffbcf3ea",
    "S_LOW_SteepsTrader_Weapons_3c4ebba4-d2ba-4f07-98ed-bc523845ce3b",
    "S_LOW_SteepsTrader_Consumables_99f983a5-e869-4712-b9db-b12272e53cc6",
    "S_LOW_SteepsTrader_BooksAndScrolls_70a074ae-db79-4f1a-9b12-62a380adbd18",
    // (Sorcerous Sundries: whichever of the three keeps its counter, by how the tower's master fared.)
    "S_LOW_LorroakanProjection_7929fdf5-73f4-43e4-9375-13c965685af2",
    "S_LOW_RolanProjection_c6a47d05-5051-42de-86b0-776fe0285cd1",
    "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b",
    "S_LOW_Tolna_46aa02d8-28e9-4ebb-876c-82fe29262d35",
    DERRYTH,
    "S_LOW_BonecloakApothecary_Mohan_f28c5212-4eaa-476b-bfa7-9c43302d54aa",
    "S_LOW_DevilsFee_Helsik_299a1c00-ff53-415e-ad8e-9bcbbae55597",
    "S_LOW_FatherCarrion_b003409c-364f-4065-94bf-7436001d890e",
    // (Thieves' tools by the handful, in the Guildhall; a penitent with a helmet for a barbarian.)
    "S_LOW_Guildhall_FetchersBrat_002_3352a47c-4259-464d-8047-65bc8a2adff9",
    "S_LOW_VoicelessPenitent_f4039bb7-7456-4c35-a45a-20aa2f23ccf5",
    // (Food and supply packs, at the Blushing Mermaid.)
    "S_LOW_BlushingMermaid_BosunGannet_d6f07cae-779b-4f10-b87c-c8117bfa1fe9",
];

/// Every round there is.
const ROUNDS: [&[&str]; 13] = [CAMP, GOBLIN_YARD, SANCTUM, GROVE, GROVE_AGAIN, MYCONIDS, ZHENTARIM, GRYMFORGE, CRECHE, LAST_LIGHT, MOONRISE, RIVINGTON, LOWER_CITY];

/// Whether `who` is a trader of one of the rounds.
pub(super) fn known(who: &str) -> bool {
    ROUNDS.iter().any(|round| round.iter().any(|trader| crate::bridge::osi::same(trader, who)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trader_of_a_round_is_named_by_its_story_object() {
        for round in ROUNDS {
            assert!(!round.is_empty());
            for (i, trader) in round.iter().enumerate() {
                assert!(trader.len() > 37 && trader.as_bytes()[trader.len() - 37] == b'_', "{trader}");
                assert!(!round[..i].contains(trader), "{trader} is gone to twice in one round");
            }
        }
        assert!(known("S_GOB_Festivities_Trader_3c9f9d17-835c-46bf-929d-240e3b4adb55") && !known("S_GOB_PainPriest_cad1854b-8f41-4038-b640-156ee0272f81"));
    }
}
