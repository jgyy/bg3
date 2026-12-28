//! The traders of the three acts, by where the story brings the party past them, and the rounds of the shops ([`super::tour`]) made of
//! them: each round a list of its own, made while its traders are still to be had (the goblins' sell until their leaders are struck at,
//! the tieflings' until they take the road, the towers' until the towers turn on the party, the Sharrans' until Viconia is fought).
//!
//! Every trader bg3.wiki lists ("List of traders", read 2026-12-18), with the game's own trade tables and story scripts to tell what each
//! sells and when it is lost (`probes/audit/vendors.md` in the bot's state directory has them ware by ware). Each is named here once, by
//! its story object, and is of one of four kinds:
//!
//! - in a round ([`ROUNDS`]), gone to on purpose: who sells what the party buys (what to wear, healing, a fight's kit, tools);
//! - a pantry ([`PANTRIES`]): food and drink only, found by the look-out for camp supplies when the larder is low;
//! - a stall of trinkets ([`TRINKETS`]): clothes, dyes, jewels, papers, flowers, music; never asked for food or kit, but sold to;
//! - shunned ([`SHUNNED`]): never traded with nor walked to (a fight, a prison, a pickpocket, a trade for Bhaal's own).
//!
//! A trader who moves with the story (Dammon, Mattis, Roah, Barcus, Derryth, Blurg, Omeluum, Araj, Mol, Volo, Talli, Ethel) keeps its one
//! story object, and is in the round of each place it sells at; one is gone to only where it stands when the round comes by (a round
//! sorts its shops by where each stands then, and leaves those off stage, dead or hostile). Many bear no trader's tag, and none of those
//! was ever found by the look-out for traders that the camp's larder is filled by: they are named here.

use crate::bridge::osi::{flat_distance, same, Pos};

// The first act: the Emerald Grove, the Risen Road, the goblin camp, the Underdark, Grymforge, the mountain pass.

/// Dammon, the tieflings' smith, at his forge in the grove's Hollow: gone from there once the goblins' leaders are dead and the
/// tieflings take the road (or the grove is raided); then in Last Light's stable, and in the Lower City's Forge of the Nine.
const DAMMON: &str = "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79";
/// Arron, the halfling of the druids by the Hollow's statue: he stays when the tieflings leave; lost if the grove is raided.
const ARRON: &str = "S_DEN_ServantPlight_005_13db744d-8a48-4131-8801-fd5fc289fdf6";
/// Auntie Ethel at her stall in the Hollow (three elixirs of hill giant strength at every restock) until the scene with Mayrina's
/// brothers in the wetlands, then the hag of the Riverside Teahouse (gone to there by no round: [`HOMES`]); in the Lower City's Blushing
/// Mermaid if she lived.
const ETHEL: &str = "S_HAG_Hag_c457d064-83fb-4ec6-b74d-1f30dfafd12d";
/// Okta, at the tieflings' cooking pot in the Hollow: food; gone with the tieflings.
const OKTA: &str = "S_DEN_Tiefling_FoodTrader_001_1b35671b-e5d7-4943-bbd0-4c816b69b7cb";
/// Mattis, the tiefling boy with the rings, in the Hollow (a trade shut at his stall sends a child for the buyer's pockets); at Last
/// Light, then in Rivington's requisitioned barn, if the tiefling children live.
const MATTIS: &str = "S_DEN_PickpocketTrader_e1fda08b-45d4-41db-84b5-20e9931ba5af";
/// Mol, who leads the tiefling children in their hideout under the Hollow: thieves' tools, scrolls, elixirs once the goblin hunt is
/// over and before the tieflings' party in camp (bg3.wiki); in the Lower City's Guildhall with the Fetcher's Brats.
const MOL: &str = "S_DEN_ThiefHideoutLeader_c8ab1ca6-96bb-467e-91c9-af87bc4d3925";
/// Zevlor, at the grove's gate: one supply pack, by barter; gone with the tieflings.
const ZEVLOR: &str = "S_DEN_TieflingLeader_475200ee-cc3c-4dbe-84b1-1820c02ea26a";
/// Nettie, the druids' apprentice in their enclave: a supply pack and a healing potion, by barter; lost with the druids.
const NETTIE: &str = "S_DEN_Apprentice_7cabf226-e34b-4556-8903-a45d0fe26caf";
/// Lakrissa, a tiefling of the grove: a little food, by barter; gone with the tieflings, then at the Lower City's Elfsong.
const LAKRISSA: &str = "S_DEN_Tiefling_010_23129d6c-8d39-4a4c-a4f6-cfc6637b597c";
/// Silfy, the tiefling girl the boy's stall sends for a buyer's pockets; at the Lower City's Heapside Strand later.
const SILFY: &str = "S_DEN_Pickpocket_540ddc1f-42c6-4347-ba03-b3cf3d3942ab";
/// Gandrel, the Gur hunter of the Sunlit Wetlands: a supply pack, by barter; his talk is of the vampire spawn he hunts.
const GANDREL: &str = "S_GLO_GurHunter_0e47fcb9-c0c4-4b0c-902b-2d13d209e760";
/// Cyrel, at the Risen Road's toll house: one of Anders' false paladins, who turn on a party with Karlach in it.
const CYREL: &str = "S_PLA_Refugee_003_bf6a657e-091c-43e5-b18a-a2ca7ca7e511";
/// Volo: caged in the goblin camp, then in the party's camp in every act once freed (the ring that blesses whoever its wearer heals);
/// lost if Wyll sends him away over his eyes.
const VOLO: &str = "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa";
/// Grat, the goblin camp's trader in its yard: closed once the camp is on alert, gone once it is fought.
const GRAT: &str = "S_GOB_Festivities_Trader_3c9f9d17-835c-46bf-929d-240e3b4adb55";
/// Roah Moonglow, left of the goblins' sanctum's entrance hall: she runs for good the moment the camp's alarm is raised, and sells at
/// Moonrise Towers if she lived (a fight in the Lower City's sewers after).
const ROAH: &str = "S_GOB_Quartermaster_646936f3-8d8d-484e-9361-cd1ed484c615";
/// Glomp the looter, in the goblin camp's yard once the goblins have left for Moonrise Towers: weapons of +1, potions, scrolls, a
/// wealthy purse. Only where the goblins won: he goes on stage as their celebration in the party's camp ends (Act1_GOB_Misc.txt,
/// `GOB_GoblinHuntCelebration_Aftermath_ClearCamp_Finish`), never once their leaders are dead.
const GLOMP: &str = "S_GOB_AftermathTrader_5e3467b4-9186-4ab2-81b8-cf379bcbd982";
/// Brem, in the Zhentarim's hideout under Waukeen's Rest (his special stock once Zarys trusts the party): lost if the Zhentarim are
/// fought.
const BREM: &str = "S_PLA_ZhentDungeon_Zhent03_8f63a70b-93e1-4841-8dea-b1f1542fd3c1";
/// Blurg of the Society of Brilliance, in the myconids' colony while they are friendly; at the Society's lodge in the Lower City.
const BLURG: &str = "S_GLO_SocietyOfBrilliance_Hobgoblin_db424bf6-81ad-463d-8974-f73f1df5af09";
/// Derryth Bonecloak, in the myconids' colony while they are friendly; at Bonecloak's Apothecary in the Lower City (or the Elfsong).
const DERRYTH: &str = "S_GLO_Derryth_2b537d2a-14c8-43b3-ab71-d537c925a2a7";
/// Omeluum, beside Blurg: it trades once its parasite is looked into; at the Society's lodge in the Lower City once freed from the Iron
/// Throne.
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// Baelen Bonecloak, in the bibberbang field once rescued, then at the apothecary: rope and a knife.
const BAELEN: &str = "S_GLO_Baelen_711bd763-780d-4132-9662-3a8a06da6b1b";
/// Corsair Greymon, at Grymforge's dock once his raft has landed: lost if pushed off it, or when the duergar are fought.
const GREYMON: &str = "S_UND_DuergarRaftCaptain_473ae3b0-d8e9-428d-9129-bbffe449b8ec";
/// Stonemason Kith, by Grymforge's statue: lost when the duergar are fought.
const KITH: &str = "S_UND_DuergarRebelMason_01_d09aecce-fad1-4aa8-9c40-c370a0ac8835";
/// Stonemason Gergerann, Kith's fellow at Grymforge, who carries the same wares (the game's trade table; bg3.wiki names only Kith).
const GERGERANN: &str = "S_UND_DuergarRebelMason_02_6b07558b-09ef-449c-8dd2-b0c2cbe809f1";
/// Barcus Wroot: in the party's camp once saved at the windmill and in Grymforge; at Last Light once the towers' prisoners are free; at
/// Angleiron's Cellar with the Ironhand gnomes in Rivington.
const BARCUS: &str = "S_FOR_UnfortunateGnome_6e45a00b-bad2-40bb-9403-147b9e92d976";
/// Lady Esther, on the trail up to Rosymorn Monastery.
const ESTHER: &str = "S_GLO_Expeditioner_5f4048ba-72ef-43c2-9528-1c9a12f3f82f";
/// A'jak'nir Jeera, the crèche's quartermistress: lost when the crèche turns on the party after the inquisitor's chamber.
const JEERA: &str = "S_CRE_Quartermistress_ffb0ec61-5739-4b34-8d27-e61b1f4500ad";

// The second act: Last Light, Reithwin, Moonrise Towers, the Gauntlet of Shar.

/// Quartermaster Talli, in Last Light's courtyard while the inn stands (Isobel safe); at Moonrise Towers' gate once the Nightsong is
/// free, to the act's end.
const TALLI: &str = "S_HAV_HavenOutcasts_HarperQuartermaster_f769815c-d437-4a45-9ae4-aebd53ec8f7c";
/// Ide, a tiefling child at Last Light: drink and a supply pack; lost with the inn.
const IDE: &str = "S_DEN_Trainee_002_bd7f31a6-98e8-46cd-97be-4347fa45d387";
/// Sister Lidwin, a nurse of Reithwin's House of Healing: healing potions and poisons while the house is at peace.
const LIDWIN: &str = "S_TWN_Hospital_Reception_CorpseTender_64198bb1-d575-4b7b-bcf9-0c58d24020f1";
/// Lann Tarv, the bugbear who sells on Moonrise Towers' ground floor while the towers take the party for their own.
const LANN_TARV: &str = "S_MOO_BugBearVendor_8cb1cace-ef98-4387-8b76-2e8efc5cfe89";
/// Araj Oblodra, the drow alchemist on Moonrise Towers' ground floor while it is at peace; at Crimson Draughts in the Lower City only if
/// blood was given her.
const ARAJ: &str = "S_MOO_InfernalVendor_511c9413-25fe-449c-a81d-4b09bc20745a";
/// The hoarding merregon, in the orthon Yurgir's lair in the Gauntlet of Shar, at a campfire there once its master is pacified: sixteen
/// potions or coatings, coatings, scrolls; lost with the band.
const MERREGON: &str = "S_SHA_Merregon_000_fbbf364f-5da0-4d60-86e4-ecf68da8fb25";
/// Balthazar, the necromancer of the Gauntlet (barter only: three scrolls to speak with the dead); the party strikes him first at the
/// Nightsong.
const BALTHAZAR: &str = "S_SHA_Necromancer_53651a9f-7ea8-444f-ba2d-224390b72f7d";
/// He Who Was, the Shadar-kai on the ruined battlefield (barter only: a trap kit, a scroll, gems).
const HE_WHO_WAS: &str = "S_SCL_ServantOfTheRaven_ShadarKai_a66dd998-1e87-433b-b147-359c0572e700";

// The third act: Rivington, Wyrm's Crossing, the Lower City, the High Hall; and the camp.

/// Exxvikyap, the githyanki at Rivington General: armour and weapons.
const EXXVIKYAP: &str = "S_WYR_Rivington_ArmoryShopkeeper_b0caa965-537c-4d10-a672-4943825b73ea";
/// Bumpnagel, with the Ironhand gnomes in Angleiron's Cellar: bombs, scrolls to lift curses, gloves.
const BUMPNAGEL: &str = "S_WYR_Ironhand_Merchant_6fbabd70-2f22-47aa-8def-78459e662ca6";
/// Ferg Drogher, the Sharran informer among Rivington's refugees: the Hellrider Longbow; gone for good once he has sent a Shadowheart
/// who turned from Shar to the House of Grief.
const FERG: &str = "S_GLO_SharranInformer_b2cf2efe-ec06-48cd-8fb7-ad596d61164f";
/// Popper, the kobold of the Circus of the Last Days: elixirs and potions.
const POPPER: &str = "S_WYR_Circus_Merchant_60e4431d-dee5-4af4-a05e-65896ec64f2f";
/// Lucretious, the circus's ringmaster: a potion of angelic reprieve and scrolls, by barter.
const LUCRETIOUS: &str = "S_WYR_Circus_Ringmaster_c95af77b-6fc3-4c73-ac7c-087124f4b1e4";
/// Boney, the circus's sculptor: scrolls of stoneskin and the like; no more after the clown's fight unless a statue was ordered.
const BONEY: &str = "S_WYR_Circus_Sculptor_f9c9d3a2-8dba-4af0-b3c0-5f3b46b10b6e";
/// Zara the Mummy, the circus's face painter: disguise kits and dyes.
const ZARA: &str = "S_WYR_Circus_FacePainter_1138b56d-1cd2-4c7b-9147-ea77709a85bd";
/// Zethino, the circus's dryad: herbs; no more once her love test is taken.
const ZETHINO: &str = "S_WYR_Circus_LoveDryad_a8bce35d-17ee-46e3-8d56-1d0d29c4a01e";
/// Lilly Beanbottom, outside the Open Hand Temple: newspapers.
const LILLY: &str = "S_WYR_Posthouse_BroadsheetSeller_ef30ef8d-d89b-4914-816c-5354ff74f516";
/// Entharl Danthelon, at Danthelon's Dancing Axe on Wyrm's Crossing: the warmaster's gauntlets, the cloak of displacement.
const DANTHELON: &str = "S_WYR_Danthelon_3570c049-effb-4839-aaae-c628b5d01456";
/// Stylin' Horst, at The Velveteen Elixir on Wyrm's Crossing: healing potions.
const HORST: &str = "S_WYR_Bridge_AlchemyMerchant_208167c3-e4ea-4308-b232-97236b1738ec";
/// Glynda Oltower, at a stall on the bridge: thieves' tools, trap kits, things to throw.
const GLYNDA: &str = "S_WYR_SouthSpanMerchants_Merchant_005_dc071697-c2aa-4dbd-81da-f9bd6d1a55b3";
/// Traveller Griska, at Fraygo's Flophouse: potions and tools.
const GRISKA: &str = "S_WYR_Flophouse_Guest_004_1478372e-c4ec-42fe-b579-81348002e316";
/// Velson Oakes, at a stall on the bridge: cooked food.
const VELSON: &str = "S_WYR_SouthSpanMerchants_Merchant_002_54eb7f3e-9584-43ef-8584-8c40a202d0bd";
/// Thodric Shedeveer, at a stall on the bridge: fish.
const THODRIC: &str = "S_WYR_SouthSpanMerchants_Merchant_004_3a9ca435-0dd9-4f7a-af75-83f480146ad2";
/// Queelia Arvis, the cook of Fraygo's Flophouse: food.
const QUEELIA: &str = "S_WYR_Flophouse_Cook_6a9de2b5-008c-404e-bbba-0c34a7a92fa4";
/// Hoots Hooligan, behind the bar of Sharess' Caress: drink.
const HOOTS: &str = "S_WYR_SharessCaress_Bartender_ab24945c-268d-4f90-b8ea-bbb11cd50157";
/// Carmen Pennygood, at Carm's Garms on the bridge: clothes and dyes.
const CARMEN: &str = "S_WYR_FigaroSister_Carmen_99c32d1b-838c-4db2-8150-d4112aedc636";
/// Roberon Silt, at a stall on the bridge: paintings and dyes.
const ROBERON: &str = "S_WYR_SouthSpanMerchants_Merchant_001_09116e76-28ca-4027-9e58-25120e5467f9";
/// Arkleia Oloril, the quartermaster of Wyrm's Rock Fortress's armoury: armour, weapons, arrows; lost if the Fist are fought.
const ARKLEIA: &str = "S_WYR_WyrmRock_ArmouryQuartermaster_831fbc36-b0df-4248-9c39-50906b715d25";
/// Vicar Humbletoes, at the Stormshore Tabernacle: healing, scrolls to raise the dead, The Reviving Hands.
const HUMBLETOES: &str = "S_LOW_TempleGuardian_32ec6ad3-c085-4fc5-943b-e2e3a05d9f2b";
/// Gloomy Fentonson, at the Stormshore Armoury: armour.
const FENTONSON: &str = "S_LOW_SteepsTrader_Armor_dc7d1866-a206-4029-81a4-ad18ffbcf3ea";
/// Fytz the Firecracker, at the Stormshore Armoury: weapons.
const FYTZ: &str = "S_LOW_SteepsTrader_Weapons_3c4ebba4-d2ba-4f07-98ed-bc523845ce3b";
/// Oliver Tefoco, at Beehive General Goods: potions, things to throw, tools, food.
const TEFOCO: &str = "S_LOW_SteepsTrader_Consumables_99f983a5-e869-4712-b9db-b12272e53cc6";
/// Nansi Gretta, at The Bibliophile: scrolls.
const NANSI: &str = "S_LOW_SteepsTrader_BooksAndScrolls_70a074ae-db79-4f1a-9b12-62a380adbd18";
/// Lorroakan's projection, at Sorcerous Sundries' counter (Birthright, the quickspell gloves): their gear is lost once Lorroakan is
/// confronted in his tower.
const LORROAKAN_IMAGE: &str = "S_LOW_LorroakanProjection_7929fdf5-73f4-43e4-9375-13c965685af2";
/// Rolan's projection: the counter's keeper once Lorroakan is dead and Rolan lives.
const ROLAN_IMAGE: &str = "S_LOW_RolanProjection_c6a47d05-5051-42de-86b0-776fe0285cd1";
/// Rolan himself, at Sorcerous Sundries while he and Lorroakan both live (the same wares).
const ROLAN: &str = "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b";
/// Tolna Tome-Monger, at Sorcerous Sundries: scrolls.
const TOLNA: &str = "S_LOW_Tolna_46aa02d8-28e9-4ebb-876c-82fe29262d35";
/// Helsik, at the Devil's Fee: potions and flasks, and her magic once she is known for a diabolist.
const HELSIK: &str = "S_LOW_DevilsFee_Helsik_299a1c00-ff53-415e-ad8e-9bcbbae55597";
/// Mystic Carrion, in Philgrave's Mansion (the hood of the weave): hostile if the party takes Thrumbo's side or breaks his jars.
const CARRION: &str = "S_LOW_FatherCarrion_b003409c-364f-4065-94bf-7436001d890e";
/// Thrumbo, hiding in a wardrobe of Vonayn's beach house: he sells in Carrion's stead once Carrion is dead.
const THRUMBO: &str = "S_LOW_Thrumbo_c20c1d4e-eea9-473b-b26e-abe5973ba0eb";
/// Mohan, by Bonecloak's Apothecary: tools, oils, scrolls.
const MOHAN: &str = "S_LOW_BonecloakApothecary_Mohan_f28c5212-4eaa-476b-bfa7-9c43302d54aa";
/// Clerk Tamara, at Felogyr's Fireworks: bombs, arrows, tools, coatings; lost if the shop is fought.
const TAMARA: &str = "S_LOW_FireworksHouse_BaniteClerk02_3d69c599-5218-4b3d-9845-3c19b8a14278";
/// Avery Sonshal, at Felogyr's Fireworks: fireworks and grenades of light.
const AVERY: &str = "S_LOW_FireworksHouse_AverySonshal_21359690-36ec-43d3-bfed-98c24f523fc7";
/// Sticky Dondo, in the Guildhall under the Lower City while the Guild is friendly: thieves' tools by the handful.
const DONDO: &str = "S_LOW_Guildhall_FetchersBrat_002_3352a47c-4259-464d-8047-65bc8a2adff9";
/// Voiceless Penitent Bareki, in the Undercity Ruins: the bonespike helmet, tools.
const BAREKI: &str = "S_LOW_VoicelessPenitent_f4039bb7-7456-4c35-a45a-20aa2f23ccf5";
/// Bosun Gannet, behind the bar of The Blushing Mermaid: food and supply packs.
const GANNET: &str = "S_LOW_BlushingMermaid_BosunGannet_d6f07cae-779b-4f10-b87c-c8117bfa1fe9";
/// Nocturne, in the Cloister of Sombre Embrace under the House of Grief: potions, coatings, scrolls; lost once Viconia is fought.
const NOCTURNE: &str = "S_LOW_ShadowheartFriend_2c10ff0f-d2ff-4dcb-8f8b-c6f870044f5d";
/// Alan Alyth, the Elfsong's innkeeper: drink and food.
const ALAN: &str = "S_LOW_Elfsong_Inkeeper_81651113-d779-44e8-9d46-d49d5577453b";
/// Chef Roveer, in the Elfsong's kitchen: food; no more once warned of the murderers' list.
const ROVEER: &str = "S_LOW_Elfsong_Reevor_3e5b30c3-ae3a-48b6-9394-11adde54ad57";
/// Severn, behind the Guildhall's bar: drink and food.
const SEVERN: &str = "S_LOW_Guildhall_Bartender_00c74e3b-5880-4525-9558-860e4f7c77e2";
/// Tender Henk, behind the bar of The Singing Lute: drink.
const HENK: &str = "S_LOW_Bartender_626fc1ed-c1ff-4dcd-a986-068a12cb7974";
/// Tender Honk, who stands in for Henk at The Singing Lute: drink.
const HONK: &str = "S_LOW_Bartender_RomanceSceneBackup_d3e6a655-b69d-4db7-9b59-dc0a9cdbfc26";
/// Old Troutman, on the Eastern Docks: fish.
const TROUTMAN: &str = "S_LOW_BeachSahuagin_Civilian_Fishmonger_ecba853d-f96a-4252-912e-3bf030b10482";
/// Figaro Pennygood, at the Facemaker's Boutique: clothes and dyes (Phlanders Hort keeps the shop if Dolor kills him).
const FIGARO: &str = "S_LOW_Figaro_3ff2b7ea-3de2-4bdc-a600-c973f290bc09";
/// Phlanders Hort, Figaro's assistant: clothes, jewels, dyes, once Figaro is dead.
const PHLANDERS: &str = "S_LOW_SerialKiller_Figaro_Assistant_000_b503ab77-c714-47de-9def-2a07aaf51d9f";
/// Omotola, at The Glitter Gala: gems and jewels, and a wealthy purse to sell to.
const OMOTOLA: &str = "S_LOW_Traders_JewelVendor_d68c344d-e491-4ca6-b88e-959e68445bb8";
/// The Honest Vendor, on the Lower City's streets: charms of copper.
const HONEST_VENDOR: &str = "S_LOW_ProtectionCharms_Vendor_52fe4f53-c376-4e9d-8675-4e41149d661d";
/// Maude, the flower girl of the graveyard: flowers and herbs.
const MAUDE: &str = "S_LOW_GraveyardFlowerGirl_7a05212e-a019-4802-aaca-7fdb98f3c872";
/// Mirie, at the House of Grief's desk: trinkets of the Sharrans.
const MIRIE: &str = "S_LOW_GriefAttendant_2d74b412-6ed8-438a-b229-6cee7a48acca";
/// Thomas C. Quirkilious, at the Chromatic Scale: instruments.
const QUIRKILIOUS: &str = "S_LOW_Traders_MusicVendor_bfb008db-a56e-4de7-bca5-e84a11619b21";
/// Dravo Flymm, at Flymm's Cobblers: shoes.
const DRAVO: &str = "S_LOW_GortashFamilyHome_GortashFather_c64a0a8c-9ee0-4453-90ff-de4a0661579c";
/// Sally Flymm, at Flymm's Cobblers: shoes.
const SALLY: &str = "S_LOW_GortashFamilyHome_GortashMother_4b652ebe-5180-4bc1-987b-4e2699987ab1";
/// News Hawker Chalara, under the Blushing Mermaid: newspapers.
const CHALARA: &str = "S_LOW_BaldursMouth_PaperBoy_SteepsStrake_5ab6a835-3ba8-430b-a1b0-01df2bdc8204";
/// News Hawker Jason, outside Bonecloak's Apothecary: newspapers.
const JASON: &str = "S_LOW_BaldursMouth_PaperBoy_14214fc7-9e83-4719-9085-04a73b2b8e16";
/// News Hawker Jonah, outside the Facemaker's Boutique: newspapers.
const JONAH: &str = "S_LOW_BaldursMouth_PaperBoy_Docks_7a5ba740-76cb-4c29-a190-ae7cb8658c81";
/// News Hawker Luan, by the gallows near the Basilisk Gate Barracks: newspapers.
const LUAN: &str = "S_LOW_BaldursMouth_PaperBoy_Stormshore_af043ce6-ed49-4bc1-9d9a-d62331f59407";
/// Skittle, the rat that sells in Heapside Prison's cells (the party is never in a prison).
const SKITTLE: &str = "S_LOW_Prison_Rat01_7ec18c86-b069-4e60-82dd-61a0263d46f0";
/// The Echo of Abazigal, at the Murder Tribunal: only for an Unholy Assassin of Bhaal.
const ABAZIGAL: &str = "S_LOW_MurderTribunal_MurderMerchant_68a568cd-1e5e-46f1-9c5f-53d3eed23bd5";
/// Yenna, the orphan who sells soup in the party's camp once she has come to it.
const YENNA: &str = "S_GLO_Yenna_d496d903-d3d6-4314-a324-18542de77b0f";
/// The Elfsong's dumbwaiter, in the party's rooms there once rented: a supply pack at every restock.
const DUMBWAITER: &str = "S_LOW_Elfsong_Camp_InvisibleDumbwaiter_1d74e772-f38f-44ea-84a3-00186f84acee";
/// Koll the Red, the circus's trader among the allies gathered before the brain: the last shop of the story.
const KOLL: &str = "S_END_CircusTrader_c94a8e45-b601-4193-bb6a-aed77692c981";

/// The party's own camp: who of its guests sells (each found only while it stands in the camp: [`super::tour`]).
pub(crate) const CAMP: &[&str] = &[VOLO, BARCUS, YENNA, DUMBWAITER];
/// The Emerald Grove, before the tieflings take the road.
pub(crate) const GROVE: &[&str] = &[DAMMON, ARRON, ETHEL, OKTA, MATTIS];
/// The grove's traders worth a second call before the goblin camp, with Karlach along and the wild country's gold: the smith,
/// the halfling and the hag. (Not the boy with the rings: a trade shut at his stall sends a child for the buyer's pockets.)
pub(crate) const GROVE_AGAIN: &[&str] = &[DAMMON, ARRON, ETHEL];
/// The goblin camp's yard, while the camp lets the party walk about (its looter in Grat's stead, where the goblins won and left).
pub(crate) const GOBLIN_YARD: &[&str] = &[GRAT, GLOMP];
/// The goblins' sanctum, before its leaders are struck at.
pub(crate) const SANCTUM: &[&str] = &[ROAH];
/// The grove after the goblin hunt, before the tieflings' party in camp (they take the road after it): its last call, with the goblin
/// camp's gold, and Mol's in the hideout. (Not the boy with the rings.)
pub(crate) const GROVE_LAST: &[&str] = &[DAMMON, ARRON, ETHEL, OKTA, MOL];
/// The myconids' colony in the Underdark.
pub(crate) const MYCONIDS: &[&str] = &[BLURG, DERRYTH, OMELUUM];
/// The Zhentarim's hideout.
pub(crate) const ZHENTARIM: &[&str] = &[BREM];
/// Grymforge, while the duergar are at peace with the party.
pub(crate) const GRYMFORGE: &[&str] = &[GREYMON, KITH, GERGERANN];
/// The githyanki crèche, before the inquisitor is met. (Lady Esther was of the round: the party left the crèche by the map for her a minute after it had come
/// in, and all the crèche's quests with it, 2026-12-25.)
pub(crate) const CRECHE: &[&str] = &[JEERA];
/// The trail over the monastery.
pub(crate) const TRAIL: &[&str] = &[ESTHER];
/// Last Light Inn (Talli wherever she stands: at Moonrise's gate once the Nightsong is free).
pub(crate) const LAST_LIGHT: &[&str] = &[TALLI, DAMMON, MATTIS, BARCUS];
/// Reithwin's House of Healing, while it is at peace.
pub(crate) const REITHWIN: &[&str] = &[LIDWIN];
/// Moonrise Towers, while the party walks them as one of the cult's own.
pub(crate) const MOONRISE: &[&str] = &[LANN_TARV, ARAJ, ROAH];
/// The Gauntlet of Shar, once its orthon is told the last justiciar is dead.
pub(crate) const GAUNTLET: &[&str] = &[MERREGON];
/// Rivington: the githyanki armourer, the Sharran informer and the boy with the rings by the barn, the Ironhand gnomes' cellar.
pub(crate) const RIVINGTON: &[&str] = &[EXXVIKYAP, FERG, MATTIS, BUMPNAGEL, BARCUS];
/// The Circus of the Last Days, once the party is let in.
pub(crate) const CIRCUS: &[&str] = &[POPPER, LUCRETIOUS, BONEY];
/// Wyrm's Crossing: Danthelon's Dancing Axe, the alchemist, the stall of tools, the flophouse's guest.
pub(crate) const WYRMS_CROSSING: &[&str] = &[DANTHELON, HORST, GLYNDA, GRISKA];
/// Wyrm's Rock Fortress, once its drawbridge is down for the party.
pub(crate) const WYRMS_ROCK: &[&str] = &[ARKLEIA];
/// The Lower City: what the party fights with, wears and drinks. (Sorcerous Sundries: whichever of its three keeps the counter, by how
/// the tower's master fared; the first round comes before he is met.)
pub(crate) const LOWER_CITY: &[&str] = &[
    HUMBLETOES,
    DAMMON,
    FENTONSON,
    FYTZ,
    TEFOCO,
    NANSI,
    LORROAKAN_IMAGE,
    ROLAN_IMAGE,
    ROLAN,
    TOLNA,
    DERRYTH,
    MOHAN,
    HELSIK,
    CARRION,
    THRUMBO,
    BLURG,
    OMELUUM,
    ARAJ,
    TAMARA,
    AVERY,
    DONDO,
    MOL,
    BAREKI,
    GANNET,
    ETHEL,
];
/// The Cloister of Sombre Embrace, before Viconia is fought.
pub(crate) const CLOISTER: &[&str] = &[NOCTURNE];
/// The allies' house before the brain.
pub(crate) const HIGH_HALL: &[&str] = &[KOLL];

/// Every round there is, in the order the story passes them.
const ROUNDS: [&[&str]; 22] = [
    CAMP,
    GROVE,
    GROVE_AGAIN,
    GOBLIN_YARD,
    SANCTUM,
    GROVE_LAST,
    MYCONIDS,
    ZHENTARIM,
    GRYMFORGE,
    CRECHE,
    TRAIL,
    LAST_LIGHT,
    REITHWIN,
    MOONRISE,
    GAUNTLET,
    RIVINGTON,
    CIRCUS,
    WYRMS_CROSSING,
    WYRMS_ROCK,
    LOWER_CITY,
    CLOISTER,
    HIGH_HALL,
];

/// Who sells food and drink only: found by the look-out for camp supplies (a round goes to none of them for its own sake).
const PANTRIES: &[&str] = &[ZEVLOR, NETTIE, LAKRISSA, IDE, VELSON, THODRIC, QUEELIA, HOOTS, ALAN, ROVEER, SEVERN, HENK, HONK, TROUTMAN];

/// Who sells nothing the party buys (clothes, dyes, jewels, paintings, papers, flowers, instruments, herbs, a rope): never asked of its
/// wares for food or a fight's kit, but sold to where its purse holds gold.
const TRINKETS: &[&str] =
    &[BAELEN, BALTHAZAR, HE_WHO_WAS, ZARA, ZETHINO, LILLY, CARMEN, ROBERON, FIGARO, PHLANDERS, OMOTOLA, HONEST_VENDOR, MAUDE, MIRIE, QUIRKILIOUS, DRAVO, SALLY, CHALARA, JASON, JONAH, LUAN];

/// Who is never traded with nor walked to, whatever the look-out finds: Cyrel (her band turns on a party with Karlach), Gandrel (his
/// talk of the vampire spawn he hunts ends in a fight as easily as not, for one supply pack), Silfy (the pickpocket), Skittle (in a
/// prison's cell) and the Echo of Abazigal (Bhaal's own only).
const SHUNNED: &[&str] = &[CYREL, GANDREL, SILFY, SKITTLE, ABAZIGAL];

/// The traders gone to only about their own stall: who, on which level, where, and how far about it. Auntie Ethel away from hers in the
/// grove is the hag at her teahouse, whose door opens on her scene.
const HOMES: &[(&str, &str, Pos, f64)] = &[
    (ETHEL, "WLD_Main_A", [193.0, 20.0, 546.0], 40.0),
    // (Rolan at Sorcerous Sundries: up in Ramazith's Tower he stands beside Lorroakan. A shopping round walked in on him there, and the fight for Dame
    // Aylin began, 2026-12-22.)
    (ROLAN, "CTY_Main_A", [10.0, 30.0, -80.0], 300.0),
];

/// The keepers of shops whom no story of the party's makes a foe: a fight with one is a mishap. (Not the hag, whoever is of the cult or the goblins, nor those some quest may set against the
/// party: Mystic Carrion, Danthelon, Rolan and Lorroakan. Nor the two at Felogyr's, who are of Bane's people and are beaten for the toys' quest: held for a mishap, that fight was taken back three
/// times in as many minutes, 2026-12-27. Nor the quartermaster of Wyrm's Rock, who stands by Gortash's garrison once it is up in arms: the way to the prison was taken back as often,
/// 2026-12-28.)
const PEACEFUL: &[&str] = &[
    DAMMON, ARRON, OKTA, MATTIS, MOL, BLURG, DERRYTH, OMELUUM, TALLI, BARCUS, HUMBLETOES, FENTONSON, FYTZ, TEFOCO, NANSI, TOLNA, MOHAN, HELSIK, THRUMBO, DONDO, BAREKI, GANNET, HORST, GLYNDA, GRISKA,
    EXXVIKYAP, BUMPNAGEL, POPPER, BONEY,
];

/// Whether `who` keeps a shop and has no quarrel with the party ([`PEACEFUL`]).
pub(super) fn peaceful(who: &str) -> bool {
    among(PEACEFUL, who)
}

/// Whether any of `list` is `who`.
fn among(list: &[&str], who: &str) -> bool {
    list.iter().any(|trader| same(trader, who))
}

/// Whether `who` is a trader named here, to be looked out for though it bears no trader's tag: one of a round, a pantry, a stall of
/// trinkets (not one shunned).
pub(super) fn known(who: &str) -> bool {
    ROUNDS.iter().any(|round| among(round, who)) || among(PANTRIES, who) || among(TRINKETS, who)
}

/// Whether `who` is never traded with nor walked to ([`SHUNNED`]).
pub(super) fn shunned(who: &str) -> bool {
    among(SHUNNED, who)
}

/// Whether `who` sells nothing the party buys ([`TRINKETS`]).
pub(super) fn trinkets(who: &str) -> bool {
    among(TRINKETS, who)
}

/// Whether `who`, standing at `at` on `level`, is away from the stall it is gone to at only ([`HOMES`]).
pub(super) fn astray(who: &str, level: &str, at: Pos) -> bool {
    HOMES.iter().any(|(trader, home, spot, wide)| same(trader, who) && *home == level && flat_distance(*spot, at) > *wide)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::{Goal, MAIN_LINE};
    use crate::play::trade::wishes::WISHES;

    /// The rounds that wait for the objectives that make them (none now: the grove's last call before the tieflings leave is made).
    const AWAITING: [&[&str]; 0] = [];

    /// Every trader named, with the list it is named in.
    fn everyone() -> Vec<&'static str> {
        let mut all: Vec<&str> = ROUNDS.iter().flat_map(|round| round.iter().copied()).collect();
        all.extend(PANTRIES.iter().chain(TRINKETS).chain(SHUNNED));
        all
    }

    #[test]
    fn every_trader_of_a_round_is_named_by_its_story_object() {
        for round in ROUNDS {
            assert!(!round.is_empty());
            for (i, trader) in round.iter().enumerate() {
                assert!(!round[..i].contains(trader), "{trader} is gone to twice in one round");
            }
        }
        for trader in everyone() {
            assert!(trader.len() > 37 && trader.as_bytes()[trader.len() - 37] == b'_' && trader.starts_with("S_"), "{trader}");
        }
        assert!(known("S_GOB_Festivities_Trader_3c9f9d17-835c-46bf-929d-240e3b4adb55") && !known("S_GOB_PainPriest_cad1854b-8f41-4038-b640-156ee0272f81"));
    }

    #[test]
    fn nobody_the_walkthrough_beats_is_held_for_a_peaceful_keeper() {
        for o in MAIN_LINE {
            if let Goal::Attack(foe) = o.goal {
                assert!(!peaceful(foe), "{}: {foe} is beaten by the plan, and the fight taken back", o.name);
            }
        }
        // (Of the garrison of Wyrm's Rock.)
        assert!(!peaceful(ARKLEIA) && known(ARKLEIA));
    }

    #[test]
    fn a_trader_is_named_once_and_of_one_kind() {
        let all = everyone();
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                assert!(!same(a, b) || a == b, "{a} and {b}: one trader by two names");
            }
        }
        let kinds = [ROUNDS.concat(), PANTRIES.to_vec(), TRINKETS.to_vec(), SHUNNED.to_vec()];
        for (i, kind) in kinds.iter().enumerate() {
            for trader in kind {
                assert!(kinds.iter().enumerate().all(|(j, other)| j == i || !among(other, trader)), "{trader} is of two kinds");
            }
        }
        assert!(known(ZEVLOR) && known(OMOTOLA) && !known(CYREL) && shunned(CYREL) && !shunned(DAMMON));
        assert!(trinkets(JONAH) && !trinkets(GANNET));
    }

    #[test]
    fn every_round_is_made_by_an_objective_at_its_moment() {
        let made = |round: &[&str]| MAIN_LINE.iter().any(|o| matches!(o.goal, Goal::Shop(shops) if shops == round));
        for (i, round) in ROUNDS.iter().enumerate() {
            assert!(!ROUNDS[..i].contains(round), "two rounds alike: {round:?}");
            // (The camp's is made every night, in camp: `tour::in_camp`.)
            if *round == CAMP {
                continue;
            }
            if AWAITING.contains(round) {
                assert!(!made(round), "{round:?} is made now: it waits no longer");
            } else {
                assert!(made(round), "no objective makes the round of {round:?}");
            }
        }
    }

    #[test]
    fn every_wished_thing_is_sold_on_a_round() {
        for wish in WISHES.iter() {
            assert!(ROUNDS.iter().any(|round| round.iter().any(|trader| trader.ends_with(wish.trader))), "{}: its trader is on no round", wish.name);
        }
    }

    #[test]
    fn the_hag_is_gone_to_at_her_stall_only() {
        assert!(!astray(ETHEL, "WLD_Main_A", [190.0, 20.0, 550.0]));
        assert!(astray(ETHEL, "WLD_Main_A", [-419.2, -8.4, 558.2]), "where the live game had her once her scene in the wetlands was over, 2026-12-18");
        assert!(!astray(ETHEL, "CTY_Main_A", [-40.0, 0.0, 260.0]), "the third act's Blushing Mermaid");
        assert!(!astray(DAMMON, "WLD_Main_A", [-40.0, 0.0, 260.0]));
        assert!(astray(ROLAN, "CTY_Main_A", [4966.8, 0.1, 705.8]), "up in Lorroakan's tower");
        assert!(!astray(ROLAN, "CTY_Main_A", [5.0, 24.0, -95.0]), "at the counter");
    }
}
