//! The game's areas and their levels, as the game's own table has them (`Public/*/Levelmaps/AreaLevelOverrides.lsx`: 99
//! entries) and as bg3.wiki's "Area level" page lists them with the places each holds (the user's table of 2026-12-14):
//! what a creature felled or a quest's step done in an area is worth is the area's level's, so each is a place the game
//! means the party to be at that level in. The rule (the user's, 2026-12-14): the party sets foot in every one of them,
//! and in none below its level.

/// An entry of the game's table of area levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Listed {
    /// the level the game gives it
    pub level: i64,
    /// its name in the game's table, without the `Stats_` there
    pub name: &'static str,
    /// its UUID there
    pub uuid: &'static str,
    /// the entry it is a part of ("" for none)
    pub parent: &'static str,
    /// the game's level (the land) it lies in
    pub land: &'static str,
    /// the places it holds, as the game's map names them
    pub places: &'static [&'static str],
}

/// An entry, written short.
const fn listed(level: i64, name: &'static str, uuid: &'static str, parent: &'static str, land: &'static str, places: &'static [&'static str]) -> Listed {
    Listed { level, name, uuid, parent, land, places }
}

/// The table, land by land as the story goes through them, each land's areas by their level.
pub(crate) const AREAS: [Listed; 99] = [
    // The first act's lands: the wilderness, and the Underdark beneath it.
    listed(1, "CAMP", "246f4c96-70dc-4018-bf5b-09c1f3bc6580", "", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_DungeonAbbey", "a400aab1-6412-438c-8e08-74c77aa9ef98", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_CaveSandstone", "cd89c5fd-78d4-4818-9fd1-60ae46e90711", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_GraniteCave", "0e2d3423-bcb5-4848-9436-6900bfeaaac6", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_Basement", "573926dc-345e-4092-a57c-b17f7fb5ecba", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_Underdark", "b657fea0-3d0e-42ce-9e3f-34989267e313", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CAMP_DungeonShar", "81fbd0dd-f3c7-4374-a929-4a5edd7552d2", "CAMP", "WLD_Main_A", &["Campsite"]),
    listed(1, "CRA_CrashSite", "cb127a10-8570-4e9c-9efa-85c8234929b7", "", "WLD_Main_A", &["Nautiloid Wreck", "Ravaged Beach"]),
    listed(2, "CHA_ChapelForest", "705ad4b5-33e1-44bd-8aff-5807c845ac3c", "", "WLD_Main_A", &["Ravaged Beach", "Overgrown Ruins"]),
    listed(2, "CHA_Crypt", "5d3e3012-af9b-462a-8aac-4c44d058f2b9", "", "WLD_Main_A", &["Chapel Entrance", "Refectory", "Dank Crypt"]),
    listed(2, "DEN_Base", "2cc671cd-051b-425c-924e-caf1cb5dea74", "DEN_Sitra'sDen", "WLD_Main_A", &["The Hollow", "Sacred Pool", "Inner Sanctum"]),
    listed(2, "DEN_Tunnels", "6be608ff-3117-4a60-bbd3-1e2e7d2eb5d2", "DEN_Sitra'sDen", "WLD_Main_A", &["Underground Passage"]),
    listed(3, "DEN_Sitra'sDen", "e5d891cc-6819-4c0b-bafe-d91526e35a13", "", "WLD_Main_A", &["Emerald Grove", "The Hollow", "Sacred Pool", "Inner Sanctum", "Secluded Cove"]),
    listed(3, "FOR_Forest", "3642c1ba-d4e9-4c50-8be6-b8e0b20df4f8", "", "WLD_Main_A", &["Forest", "Blighted Village"]),
    listed(3, "FOR_OwlbearCave", "c5470bb1-87ab-438c-bd8f-856fda6e8f7a", "", "WLD_Main_A", &["Owlbear Nest"]),
    listed(3, "FOR_MillCellar", "c0ca3838-ebaf-40d2-a9d4-8000b2a796d3", "FOR_Forest", "WLD_Main_A", &["Windmill Cellar"]),
    listed(3, "FOR_ThayanCellar", "b544afce-44eb-4310-afec-c134b5048b13", "FOR_Forest", "WLD_Main_A", &["Apothecary's Cellar"]),
    listed(3, "FOR_Bottomless", "d9fb501a-9220-4dec-bce3-66963ae49e5f", "FOR_Forest", "WLD_Main_A", &["Whispering Depths"]),
    listed(3, "GOB_GoblinCamp", "4fc1a11a-c4d7-4d66-aa6e-ffbafac8d747", "", "WLD_Main_A", &["Goblin Camp"]),
    listed(3, "GOB_GoblinThrone", "8afe55c9-911e-4ba8-86be-5f9b366a2949", "GOB_GoblinCamp", "WLD_Main_A", &["Shattered Sanctum", "Worg Pens"]),
    listed(4, "HAG_HagForest", "85932019-f45a-4b42-936f-e0ed9a6ec9e1", "", "WLD_Main_A", &["Sunlit Wetlands", "Decrepit Sanctuary", "Riverside Teahouse"]),
    listed(4, "HAG_HagLair", "c70e6802-6ecc-43c1-bd90-7365ef30f218", "", "WLD_Main_A", &["Overgrown Tunnel"]),
    listed(4, "PLA_Plains", "81fb552a-982c-4ea8-939c-aebecb7b33d8", "", "WLD_Main_A", &["The Risen Road", "Waukeen's Rest", "Mountain Pass"]),
    listed(4, "PLA_TollhouseCellar", "d979d91b-de9c-4994-905e-40dd9131f823", "PLA_Plains", "WLD_Main_A", &["Risen Road Toll House"]),
    listed(4, "PLA_ZhentHideout", "8e3b6144-219d-41a6-b93c-530cb5e4b970", "PLA_Plains", "WLD_Main_A", &["Zhentarim Basement"]),
    listed(
        4,
        "UND_Underdark",
        "55dab4d2-f41f-440c-8204-3adf9a8f3c97",
        "",
        "WLD_Main_A",
        &["Underdark", "Arcane Tower", "Ebonlake Grotto", "Decrepit Village", "Dread Hollow", "Selûnite Outpost", "Storehouse"],
    ),
    listed(5, "UND_KuotoaVillage", "739d67ac-d72e-4b85-aa9d-089a7d6cc648", "UND_Underdark", "WLD_Main_A", &["The Festering Cove"]),
    listed(5, "UND_Rafts", "cfe3a440-0435-4d49-bc6c-e29c0ff6cfe3", "UND_KethericCity", "WLD_Main_A", &[]),
    listed(5, "UND_KethericCity", "99328fe1-ee8e-4053-a472-66906307dc9f", "", "WLD_Main_A", &["Grymforge"]),
    // The Mountain Pass.
    listed(5, "CRE_GithCreche", "54938b37-e81d-49f6-901b-81794c2fbb2e", "", "CRE_Main_A", &["Rosymorn Monastery Trail", "Rosymorn Monastery", "Crèche Y'llek"]),
    // The shadow-cursed lands.
    listed(5, "SCL_RuinedBattlefield", "f4ec7b66-d1e7-4212-b989-bb4330c9135b", "", "SCL_Main_A", &["Ruined Battlefield"]),
    listed(5, "SCL_KethericEntrance", "a6c012df-e151-4f5a-ae0a-a27ac3e0f3a5", "SCL_RuinedBattlefield", "SCL_Main_A", &[]),
    listed(5, "SCL_Camp", "e16bf254-d775-449b-a5b4-8d9cdd7b6eb4", "SCL_RuinedBattlefield", "SCL_Main_A", &["Campsite"]),
    listed(6, "HAV_Haven", "4d717266-a5d1-4859-ab70-8e8ad94f1fd2", "", "SCL_Main_A", &["Last Light Inn"]),
    listed(6, "HAV_Basement", "c4b1987a-5ad8-4044-a676-640f1b4c645e", "HAV_Haven", "SCL_Main_A", &["Last Light Inn - Cellar"]),
    listed(6, "HAV_Camp", "c1fb63b0-5dc8-4aab-942c-2c49faefec0e", "HAV_Haven", "SCL_Main_A", &["Campsite"]),
    listed(6, "TWN_Town", "c80c2c55-ce44-4997-b38c-3ed5c51fefad", "", "SCL_Main_A", &["Reithwin Town"]),
    listed(6, "TWN_Subs", "06d9861d-441d-4c75-98ed-b3b44f85d745", "TWN_Town", "SCL_Main_A", &[]),
    listed(7, "TWN_Mausoleum", "5419d632-b082-46b3-8b03-a3d821efb36a", "TWN_Town", "SCL_Main_A", &["Grand Mausoleum"]),
    listed(7, "SHA_SharTemple", "27578949-7c0f-4faf-b2bc-702190c101f0", "", "SCL_Main_A", &["Gauntlet of Shar"]),
    listed(7, "SHA_Nightsong", "69fae777-0736-4321-8f7e-6c5eef53315e", "SHA_SharTemple", "SCL_Main_A", &["Gauntlet of Shar"]),
    listed(7, "SHA_Camp", "25c3b101-d4fc-4f72-b46d-ed9849e61227", "SHA_SharTemple", "SCL_Main_A", &["Campsite"]),
    listed(7, "MOO_MoonriseTowers", "4a1cbd6d-15d3-48be-9669-94c5e32bf4dd", "", "SCL_Main_A", &["Moonrise Towers"]),
    listed(8, "MOO_Camp", "b444c04c-95af-4b9b-8d9c-e2f0a278686c", "MOO_MoonriseTowers", "SCL_Main_A", &["Campsite"]),
    listed(8, "MOO_MoonriseDungeon", "2d30b88b-f311-4d85-9835-a0971fc304ab", "MOO_MoonriseTowers", "SCL_Main_A", &["Moonrise Towers Prison"]),
    listed(8, "COL_MindflayerColony", "1e61e53c-3c83-48ae-8696-566904237c67", "", "SCL_Main_A", &["Mind Flayer Colony"]),
    // The camp on the road between the acts.
    listed(9, "INT", "316425e7-209b-4ea6-8bdf-dff72e987204", "", "INT_Main_A", &[]),
    // Rivington and Wyrm's Crossing.
    listed(9, "WYR_WyrmsCrossing", "e359a849-5032-4c15-adc5-10af78edeb85", "", "BGO_Main_A", &["Wyrm's Crossing"]),
    listed(9, "WYR_WyrmsRock", "d1082b10-8440-47e1-9742-32bd97e3f865", "WYR_WyrmsCrossing", "BGO_Main_A", &["Wyrm's Rock Fortress"]),
    // The Lower City, and what lies under and behind it.
    listed(10, "CMP_CTY_Elfsong", "a4f39099-da53-4e84-a0e2-4c7c496745db", "", "CTY_Main_A", &["Campsite"]),
    listed(10, "CTY_BaldursMouth_Basement", "9fd595c0-5ed2-406a-b635-fa4b02f7ce29", "", "CTY_Main_A", &["Baldur's Mouth"]),
    listed(10, "CTY_ElfsongBasement", "c326b55e-32ea-4327-aed2-3b2fbe4bd98c", "", "CTY_Main_A", &["Elfsong Tavern"]),
    listed(10, "CTY_Heapside_Prison", "d187573b-34bf-4c82-831b-8fa0832ebb67", "", "CTY_Main_A", &["Basilisk Gate Barracks"]),
    listed(10, "CTY_LowerCity", "4d9acf0c-d5ac-4f53-8f9b-d74379b5e72d", "", "CTY_Main_A", &["Lower City"]),
    listed(10, "CTY_BloodMerchantLab", "48929bda-2ccf-4f21-8e7a-1a11ecd85faa", "CTY_LowerCity", "CTY_Main_A", &["Crimson Draughts"]),
    listed(10, "CTY_BonecloaksApothecary_Basement", "ec0cbc96-50d8-47fe-9d3a-5863aac782ab", "CTY_LowerCity", "CTY_Main_A", &["Bonecloak's Apothecary"]),
    listed(10, "CTY_Catacombs", "cbfc19c2-3fbd-4f73-85d2-1e8de2e3b2cb", "CTY_LowerCity", "CTY_Main_A", &[]),
    listed(10, "CTY_DevilandSmithBasement", "fa170e45-4806-47fc-809c-348ca5495a1b", "CTY_LowerCity", "CTY_Main_A", &["Forge of the Nine"]),
    listed(10, "CTY_DjinniLamp", "11911fb3-65b0-4501-9931-67fec8bbc644", "", "CTY_Main_A", &[]),
    listed(10, "CTY_FigaroBasement", "472179fc-9c00-4c63-9a3a-9c1832127a4d", "CTY_LowerCity", "CTY_Main_A", &["Facemaker's Boutique"]),
    listed(10, "CTY_FireWorks_Basement", "2a3a7e6e-2626-4805-a08e-cea3e203b92b", "CTY_LowerCity", "CTY_Main_A", &["Felogyr's Fireworks"]),
    listed(10, "CTY_GardenTools", "40c8a60f-65cf-4321-9854-b9c1c8ba75d0", "CTY_LowerCity", "CTY_Main_A", &[]),
    listed(10, "CTY_Golbraith_Basement", "5171e6bb-bf50-455f-9bf0-510a81c729d7", "CTY_LowerCity", "CTY_Main_A", &["Golbraith's Cellar"]),
    listed(10, "CTY_Groundkeeper_Basement", "61d83d13-e0ba-4909-b754-31871c59b4d4", "CTY_LowerCity", "CTY_Main_A", &["Lavernica's Home"]),
    listed(10, "CTY_GuildhallBasement", "0fe924c3-9387-416f-ad00-710fadb37212", "", "CTY_Main_A", &["Guildhall"]),
    listed(10, "CTY_HagSurvivor_Basement", "7e6c06c4-f425-4045-a93a-5a6284070395", "CTY_LowerCity", "CTY_Main_A", &["Old Garlow's Place"]),
    listed(10, "CTY_Highberrys_Cellar", "28e72471-ada8-41c9-b9e6-24bcaef3e3d7", "CTY_LowerCity", "CTY_Main_A", &["Highberry's Home"]),
    listed(10, "CTY_LodgeBasement", "65f52ab3-c87d-4bbe-bfd2-00a60cc51c80", "CTY_LowerCity", "CTY_Main_A", &["The Lodge"]),
    listed(10, "CTY_MusicStore_Basement", "5b37bcc7-632f-450e-acb8-bea10067681d", "CTY_LowerCity", "CTY_Main_A", &["Chromatic Scale"]),
    listed(10, "CTY_Peartree_Basement", "11640b67-8ee3-4b5d-9a77-f68916059b56", "CTY_LowerCity", "CTY_Main_A", &["Peartree House"]),
    listed(10, "CTY_PhilgraveBasement", "c4a272c5-1d72-47d0-b29b-c8222851a1cc", "CTY_LowerCity", "CTY_Main_A", &["Philgrave's Mansion"]),
    listed(10, "CTY_Rainforest_Basement", "f4122a31-1eef-47e6-8795-12f9782b48cc", "CTY_LowerCity", "CTY_Main_A", &["Rainforest's Home"]),
    listed(10, "CMP_Slums", "81fbb859-b3f7-4e80-88eb-e14458e6bc75", "", "CTY_Main_A", &["Campsite"]),
    listed(10, "CTY_Tabernacle_Basement", "1c21a150-eab0-40c6-b5b0-41c8a6a17d81", "CTY_LowerCity", "CTY_Main_A", &["Stormshore Tabernacle"]),
    listed(10, "CTY_Thumbo_Basement", "22f30832-2b96-48d6-b66a-72a87aadadcf", "CTY_LowerCity", "CTY_Main_A", &["Vonayn's Home"]),
    listed(11, "CTY_BlushingMermaidCellar", "1f4ea69b-ec6a-4fdd-a3a1-b5bac41f5ebe", "", "CTY_Main_A", &["The Blushing Mermaid"]),
    listed(11, "CTY_DockwarehouseBasement", "bb6ae7b3-b078-4cad-a57a-d21248fb6434", "", "CTY_Main_A", &["Flymm Cargo"]),
    listed(11, "CTY_JaheiraBasement", "115be7b7-8ba6-41db-a1b0-1e214c5e38c7", "", "CTY_Main_A", &["Elerrathin's Home"]),
    listed(11, "CTY_MurderTribunal", "cf15ae3f-2811-4d4c-bffe-fe8b170be15b", "", "CTY_Main_A", &["Candulhallow's Tombstones"]),
    listed(11, "CTY_SharranGrotto", "3123c265-bcc8-4431-9a44-585d81ec5747", "", "CTY_Main_A", &["House of Grief"]),
    listed(11, "CTY_Sewers", "52cba64e-747e-4e2a-a944-85a9292636a5", "", "CTY_Main_A", &["Lower City Sewers"]),
    listed(11, "CTY_SteelWatchLabControlCenter", "34843511-217f-4f5f-b8f8-f473ee6e19f3", "", "CTY_Main_A", &["Steel Watch Foundry"]),
    listed(11, "CTY_WQH_Basement", "d56754e9-3694-4ec7-89bc-871a1725f620", "", "CTY_Main_A", &["Water Queen's House"]),
    listed(11, "CTY_AncientLair", "1bcba602-1572-4788-9464-6c390a7ab5d9", "CTY_Sewers", "CTY_Main_A", &["Ancient Lair"]),
    listed(11, "CTY_CountingHouseVaultConnection", "faf4f3ed-e9a5-460c-ba46-131b021ae13b", "", "CTY_Main_A", &["The Counting House"]),
    listed(11, "CTY_Submersible", "2f76d70e-a899-4225-b438-53764cc3b716", "", "CTY_Main_A", &["Submersible"]),
    listed(12, "CTY_CazadorChapel", "9f923966-15bf-41bb-bbe5-0d142b46f458", "", "CTY_Main_A", &["Szarr Palace", "Cazador's Dungeon"]),
    listed(12, "CTY_CazadorPalace", "aaa1eeea-74af-490d-8350-a36c110c1072", "", "CTY_Main_A", &["Szarr Palace"]),
    listed(12, "CTY_BhaalsTemple", "96d29e10-01cb-4133-8715-18c567cfcb9e", "", "CTY_Main_A", &["Bhaal Temple"]),
    listed(12, "CTY_HouseOfHope", "e9e4d04f-e450-46ab-b1cf-bf7997c411b3", "", "CTY_Main_A", &["House of Hope"]),
    listed(12, "CTY_Ramazith", "d79d67f1-cac9-48d9-acd5-20d5839d585c", "", "CTY_Main_A", &["Ramazith's Tower"]),
    listed(12, "CTY_CazAttic", "fbf0e037-a1a1-47ab-ad27-03ab31d161e2", "CTY_CazadorPalace", "CTY_Main_A", &["Szarr Palace - Attic"]),
    listed(12, "CTY_CazSideroom", "c363282d-08de-4974-991c-4e5dbdbaeb4e", "CTY_CazadorPalace", "CTY_Main_A", &["Szarr Palace - Ballroom"]),
    listed(12, "CTY_SorcerousSundriesBasement", "dea64172-1891-4086-8b95-57e735b3fd35", "CTY_Ramazith", "CTY_Main_A", &["Sorcerous Sundries"]),
    // The Iron Throne.
    listed(11, "IRN_IronThrone", "49a51492-f32e-4c24-ae60-6b92f827edad", "", "IRN_Main_A", &["Iron Throne"]),
    // The end: the Upper City and the brain.
    listed(12, "END_HighHall", "0cdf1ef6-8a39-48af-b16c-3279ab9c2d1c", "", "END_Main", &["High Hall"]),
    listed(12, "END_HighHallSewer", "71ce22c9-073f-433d-8605-df0585c98f01", "", "END_Main", &["Upper City Sewers"]),
    listed(12, "END_MorphicPool", "5dcbf925-c04c-49d1-8cec-d7d9f6e22e55", "", "END_Main", &["Morphic Pool"]),
    listed(12, "END_BrainBattle", "2fae42f0-74a8-42f8-81be-5460ce1111b4", "END_HighHall", "END_Main", &["Morphic Pool"]),
];
