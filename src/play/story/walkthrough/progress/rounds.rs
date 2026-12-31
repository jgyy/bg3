//! The rounds over the lands past the first act's: which of a land's errands are gathered and done in one walk through them all, not one after the other as the line names them.
//!
//! The first act's land has had such a round since 2026-12-24 (`act1::nearest`); every other was gone through in the line's order, which names its errands quest by quest: over the
//! shadow-cursed lands that is a walk of eighteen kilometres, from the House of Healing to the Masons' cellar and back past the same doors ("there are a lot of wasted movements and i want
//! all of these to be fixed", the user, 2026-12-25). So the errands of a land that nothing of the story hangs on are drawn together here, before the hunts over it, and `act1::nearest`
//! takes the first of the shortest round through those that can be done.

use super::super::city::urge::Lead;
use super::super::undone::{artist, brewer::DRINKS};
use super::super::{act2, branches, Objective};

/// The rounds over a land: its errands, and where in the line they are done.
pub(in crate::play::story::walkthrough) struct Round {
    /// the land
    level: &'static str,
    /// the rounds made over it, one for each part of it that the story opens
    legs: &'static [Leg],
    /// those of their steps that lie nowhere on a round (what is said in the camp): moved with the rest, and taken up once nothing of the round is left to walk to
    elsewhere: &'static [&'static str],
    /// the steps that build on another with no flag of the story to ask for: each with the one it comes after
    pub(in crate::play::story::walkthrough) after: &'static [(&'static str, &'static str)],
    /// the stretches gone through whole, place by place, in an order of the land's own
    course: &'static [Haul],
}

/// Stretches of the line done one after the other, in the order the party comes past their places, and where in the line.
struct Haul {
    /// the step of the line they stand before
    before: &'static str,
    /// the stretches, each by its first and its last step
    stretches: &'static [(&'static str, &'static str)],
}

/// The Lower City once its streets are gone over: one way through it, from the sewers to the bridge, and the boat after it. (By the line the party went from the undercity's doors up to Sundries
/// for its tower and down again to Orin, twice more to Sundries, twice to the docks, and with Mol's contract from the Devil's Fee into the sewers and out again: "try to make the game as
/// efficient as possible lesser back and forth", the user, 2026-12-25.)
const THROUGH_THE_CITY: &[Haul] = &[
    // (The Elfsong's cellar is gone down into once: the githyanki behind its cask are among the best paid fights of the city, and were left for a second visit with the party 3,900 points short of
    // the eleventh level. "getting close to level 11 faster farm the exp thanks", the user, 2026-12-27.)
    Haul {
        before: "come back up from the Elfsong's cellar",
        stretches: &[
            ("open the Elfsong's wine cask", "fight the githyanki behind the Elfsong's wine cask"),
            ("look about the hall of the Emperor's hideout", "take Balduran's old sword from the Emperor's hideout"),
        ],
    },
    Haul { before: "take the parasite from the Mermaid's cellar", stretches: &[("tell the Elfsong's cook that his rats are dead", "tell the Elfsong's cook that his rats are dead")] },
    Haul {
        before: "go back to Wyrm's Rock for Gortash",
        stretches: &[
            // (The sewers and the undercity below them, the Stone Lord and the Guild behind the party.)
            ("find the waypoint City Sewers", "find the waypoint City Sewers"),
            ("find the waypoint Undercity Ruins", "find the waypoint Undercity Ruins"),
            // (Among the streets' errands it was the first stop of the round from the docks, 667 m down to the ruins and back up again, with the temple beside it still to come, 2026-12-28.)
            ("take Dribbles' head from the hanged by the ruins", "take Dribbles' head from the hanged by the ruins"),
            ("find the waypoint Temple of Bhaal", "find the waypoint Temple of Bhaal"),
            ("grow to level 12 for Bhaal's temple", "open Bhaal's temple with the amulet"),
            ("go to Orin in her temple", "send Halsin home from Orin's altar"),
            // (The west: the House of Grief, then the docks.)
            ("ask leave at the House of Grief", "free Shadowheart's parents from the Chamber of Loss"),
            ("look into the cellars by Gortash's people", "climb out of the submersible"),
            ("hear Ravengard out in camp with Wyll", "hear Ravengard out in camp with Wyll"),
            ("pick the gate in the Foundry's fence", "overload the Steel Watch's switchboard"),
            // (Freed from the Throne he thanks the party in the lodge, 270 m north of the docks: of no course, he was gone to from the submersible, and the Foundry beside it come back to.)
            ("take Omeluum's thanks at the Society's lodge", "take Omeluum's thanks at the Society's lodge"),
            // (Up from the docks past two of the murdered clown's cellars.)
            ("unlock Rainforest's house", "go down the hatch of Rainforest's house"),
            ("take Dribbles' foot from Rainforest's cellar", "take Dribbles' foot from Rainforest's cellar"),
            ("take Dribbles' leg from Lavernica's cellar", "take Dribbles' leg from Lavernica's cellar"),
            ("creep into Mystic Carrion's cellar", "creep back out of Mystic Carrion's cellar"),
            // (Sorcerous Sundries, all of it at one coming: its wares while its master lives, the vault, and the tower. Dame Aylin hears of him in the camp only once the party has met him, and
            // he is gone back to with her from where the party stands.)
            ("stock up in the Lower City's shops", "stock up in the Lower City's shops"),
            ("open Tolna's office", "leave Tolna's office by the map"),
            ("step into Ramazith's Tower", "leave Ramazith's Tower"),
            ("read the Tharchiate Codex", "let Gale read the Annals of Karsus"),
            ("tell Dame Aylin of Lorroakan", "sleep until Dame Aylin is back from the tower"),
            ("hear Elminster out for Gale", "hear Elminster out for Gale"),
            // (Told of her summons he goes ahead to her shrine and waits there, out of the party: gone to at once, and the fourth is had back. Left for after the palace, the party walked over to him
            // in the middle of that, turned round twelve metres from her statue, and was to come there once more, 2026-12-28.)
            ("bring Gale before Mystra", "bring Gale before Mystra"),
            // (Szarr Palace, and with Astarion along still the Gur, who camp by Mystra's altar and the way to the bridge.)
            ("talk past the guards of the Central Watch Tower", "ride the dais down to Cazador's dungeon"),
            ("find the waypoint Cazador's Dungeon", "find the waypoint Cazador's Dungeon"),
            ("open the gate to Cazador's cells", "tell the Gur that Cazador is dead"),
            // (The ground no errand led over, the last thing in the city: standing in the line where it does, it came before all of the above, and the party was off round the docks with Orin, the
            // cloister and the Throne still to come, 2026-12-28.)
            ("walk what is left of the Lower City", "walk what is left of the Lower City"),
        ],
    },
    // (The House of Hope after Gortash: what is wanted of it is told by Raphael in Sharess' Caress, over the same bridge, and Helsik leads nobody there who does not know it. Before the
    // last shopping, which makes up for what the house costs.)
    Haul { before: "grow strong enough for the brain", stretches: &[("promise Helsik the gauntlets for a way into the House of Hope", "settle up with Helsik for the gauntlets")] },
    // (Voss and Mol are in the sewers, on the way down to the boat.)
    Haul {
        before: "take the boat to the Morphic Pool",
        stretches: &[
            // (From the Guild's hall west through the sewers: whoever never got home stands at their far end. Of no course, that errand came before Helsik, whose shop the party stood over, and
            // took it 667 m on foot past Mol and Voss, 2026-12-30.)
            ("show Mol the contract she signed with Raphael", "show Mol the contract she signed with Raphael"),
            ("show Voss the Orphic Hammer", "show Voss the Orphic Hammer"),
            ("see Karlach off, who never got home", "see Karlach off, who never got home"),
            ("find the waypoint Morphic Pool Dock", "find the waypoint Morphic Pool Dock"),
        ],
    },
];
/// The shadow curse lifted as the round over its land ends, and not after the Gauntlet: Halsin's portal is at the inn's shore, Oliver's house by the battlefield and his night-dome in Reithwin's
/// square, all of them ground the round's errands lead over; the vines lie beyond them on the way south. (Art woken and Halsin at his bedside, the party set out for the vines, 554 m, and was
/// to come back for all of this: "be even more efficient in walking, no wasted movements", the user, 2026-12-29.)
const THE_CURSE: &[Haul] =
    &[Haul { before: "explore the shadow-cursed lands", stretches: &[("ask Art Cullagh's body where Thaniel is", "let Oliver give Thaniel his strength back"), (act2::VINES, act2::VINES)] }];

/// One round: the errands done in one walk before the story goes on.
struct Leg {
    /// the step of the line the round is made before
    before: &'static str,
    /// the stretches of the line that are of the round, whole
    stretches: &'static [&'static [Objective]],
    /// the single steps that are of it beside those
    steps: &'static [&'static str],
}

/// The rounds, land by land.
pub(in crate::play::story::walkthrough) const ROUNDS: [Round; 3] = [
    // (After the pixie's ward, the Last Light Inn and the drider's ambush, which the main story makes in one stretch; before the hunts over the land, so that those find the ground
    // the errands went over cleared. Each errand waits for its own area's level, as ever.)
    Round {
        level: "SCL_Main_A",
        legs: &[Leg {
            before: "explore the shadow-cursed lands",
            stretches: &[act2::side::LINE, branches::orchid::ON_THE_LINE, act2::sweep::PAID],
            steps: &[
                "face the toll collector of Reithwin",
                "hear He Who Was out",
                "take the Harpers' ledger from The Waning Moon",
                DRINKS.name,
                "hand He Who Was the ledger and judge Madeline",
                // (The fights under the morgue, whose door the party beats the shadows at: they were left for the way back from the night-dome, a second walk to the same door.)
                "strike down the sleepers of Reithwin's morgue",
                "throw the hidden lever in the lab of Reithwin's morgue",
                "open the morgue's door to the cliff",
                "spring the ambush in the pit under Reithwin's morgue",
                "meet Vlaakith's hunters at Reithwin's west end",
            ],
        }],
        elsewhere: &[
            "tell Arabella in camp her parents are dead",
            "tell Halsin of the Flaming Fist at the Last Light Inn",
            "ask Shadowheart about herself on the way",
            "give Shadowheart a night orchid on the way",
        ],
        after: &[
            ("open the Masons' Guild's inner wall", "open the Masons' Guild's hidden wall"),
            ("read the masons' log in their hidden cellar", "open the Masons' Guild's hidden wall"),
            ("go down into the Sharran sanctuary", "open the door under the Ketheric statue"),
            ("honour the sanctuary's three statues", "go down into the Sharran sanctuary"),
            ("take the Shar altar's blessing", "honour the sanctuary's three statues"),
            ("take Art Cullagh's lute from the House of Healing", "fight Malus Thorm in the House of Healing"),
            ("fight Malus Thorm in the House of Healing", "buy from the House of Healing's nurse"),
            ("hand He Who Was the ledger and judge Madeline", "take the Harpers' ledger from The Waning Moon"),
            ("hand He Who Was the ledger and judge Madeline", "hear He Who Was out"),
            // (He takes it at the first meeting from whoever has it: heard out before, he was walked back to across the land, 366 m of 700 gone over twice, 2026-12-27.)
            ("hear He Who Was out", "take the Harpers' ledger from The Waning Moon"),
        ],
        course: THE_CURSE,
    },
    // (Rivington on this side of the checkpoint, then the bridge on its other side. The line crossed over first and came back for all of Rivington's quests from the coronation, over the
    // whole length of the bridge, and once more for its traders.)
    Round {
        level: "BGO_Main_A",
        legs: &[
            Leg {
                before: "go round the South Span checkpoint by the cliff",
                stretches: &[],
                steps: &[
                    "take the smugglers' parasite at Rivington's beach",
                    "take the parasites aboard the smugglers' ship",
                    "strike down the newborn mind flayer in Rivington's windmill",
                    "take the newborn mind flayer's brain",
                    "eat the newborn mind flayer's brain for its power",
                    "agree to carry the strange ox into the city",
                    "pick up the apple the strange ox turned into",
                    "hear the Gur's leader out",
                    "be let into the circus",
                    "pick Akabi's pocket for the djinni's ring",
                    "spin the djinni's wheel with the djinni's ring in hand",
                    "buy from the circus's traders",
                    "go on stage for the circus's clown",
                    "tell the ringmaster of her clown",
                    "dig behind the circus's stage",
                    "take the rat's note out of the chest",
                    "read the rat's note",
                    "talk Popper out of Dribbles' hand",
                    "take on the search for the postmaster's letters",
                    "have Tara leave the posthouse's pigeons be",
                    "take the first of the missing letters",
                    "take the second of the missing letters",
                    "hand the postmaster his letters",
                    "find the key to Arfur's chest",
                    "take the letter out of Arfur's chest",
                    "read the letter from Arfur's cellar",
                    "have Manip Nestor let the party into the barn",
                    "look at the toys in the refugees' barn",
                    "have Arfur let the refugees stay in his house",
                    "open Father Lorgan's chest",
                    "take Father Lorgan's diary from under the false bottom",
                    "read Father Lorgan's diary",
                    "take Dribbles' torso from under the Open Hand",
                    "buy from Rivington's traders",
                    // (Once the city is done with, on the one way down from Wyrm's Rock.)
                    "bring the ringmaster all of her clown",
                ],
            },
            Leg {
                before: "come to Wyrm's Rock's drawbridge",
                stretches: &[],
                steps: &[
                    "take Manip Falcäo's task",
                    "buy from Wyrm's Crossing's traders",
                    // (Talked round in his house, he goes to Sharess' Caress.)
                    "have Arfur tell who sent the toys",
                    "take the coronation pass from the bath in Sharess' Caress",
                    "ask Danthelon for the key to the Harpers' cellar",
                    "unmask the false Harpers in Danthelon's cellar",
                    "climb the flophouse's ladder to its top floor",
                    "go through the wardrobe in the flophouse",
                    "look under the bed in the flophouse's den",
                    "come back out of the flophouse's den",
                    "tell Mamzell what became of Ffion",
                    // (Come back over the bridge with the city done, the party goes down it once, from Wyrm's Rock to the circus: the Caress lies on the way to the pigeons, and the devil in it was
                    // left for after them, 2026-12-30.)
                    "hear Raphael out in Sharess' Caress",
                    "promise Voss to free Orpheus",
                ],
            },
        ],
        elsewhere: &[],
        after: &[
            ("take the parasites aboard the smugglers' ship", "take the smugglers' parasite at Rivington's beach"),
            ("pick Akabi's pocket for the djinni's ring", "be let into the circus"),
            ("spin the djinni's wheel with the djinni's ring in hand", "pick Akabi's pocket for the djinni's ring"),
            // (A spin costs 500 gold: the traders have what is left of the purse.)
            ("buy from the circus's traders", "pick Akabi's pocket for the djinni's ring"),
            ("buy from the circus's traders", "be let into the circus"),
            ("go on stage for the circus's clown", "be let into the circus"),
            ("tell the ringmaster of her clown", "go on stage for the circus's clown"),
            ("dig behind the circus's stage", "tell the ringmaster of her clown"),
            ("have Tara leave the posthouse's pigeons be", "take on the search for the postmaster's letters"),
            ("take the first of the missing letters", "have Tara leave the posthouse's pigeons be"),
            ("take the second of the missing letters", "have Tara leave the posthouse's pigeons be"),
            ("hand the postmaster his letters", "take the first of the missing letters"),
            ("hand the postmaster his letters", "take the second of the missing letters"),
            ("look at the toys in the refugees' barn", "have Manip Nestor let the party into the barn"),
            ("have Arfur let the refugees stay in his house", "look at the toys in the refugees' barn"),
            ("go through the wardrobe in the flophouse", "climb the flophouse's ladder to its top floor"),
            ("promise Voss to free Orpheus", "hear Raphael out in Sharess' Caress"),
        ],
        course: &[],
    },
    // (The Lower City's streets, once its shops are seen to and before the murderers are gone after: what asks for no level and no other quest. Its stretches that hang together in one place,
    // the sewers to the Stone Lord, the Sorcerous Vault, Szarr Palace, the House of Hope, stay whole in the line.)
    Round {
        level: "CTY_Main_A",
        legs: &[Leg {
            before: "take the murderers' list from Rainforest's home",
            stretches: &[artist::LINE],
            steps: &[
                // (He keeps the forge by the first round's shops: he was traded with, the iron in the pack, and left for a second coming, 2026-12-27.)
                "have Dammon mend Karlach's heart",
                "sleep until Karlach's heart can be mended further",
                "have Dammon finish Karlach's heart",
                "face the sahuagin on the Strand's beach",
                "meet the hag's survivors at Old Garlow's Place",
                "break the doll that hexes Mayrina",
                "strike down the hag's spy",
                "hear Mayrina out on the hag",
                "free Volo from the mob at the docks",
                "see through the trunks on the foundry's ship",
                "take the parasites of the foundry's shipment",
                "take the parasite from the Lodge",
                "take the parasite from Sorcerous Sundries",
                "tread the code of the Counting House's great door",
                "have Astarion pick the Counting House's sixth vault for its parasite",
                "take the parasite from the laboratory under Crimson Draughts",
                "hear what Nina Dortmell is at in the graveyard",
                "tell the Mortarch of Nina",
                "hear the Mortarch and Nina out",
                "break the boards of Crimson Draughts",
                "break the other boards of Crimson Draughts",
                "break the boards of Peartree's house",
                "meet the gremlin in the Baldur's Mouth's press",
                "take the piece that praises the party off the press's shelf",
                "load the press with the piece that praises the party",
                "walk into the Bhaalists' ambush in Bloomridge Park",
                "win a pass to the Counting House's vaults",
                "show the pass at the Counting House's stairs",
                "show the pass before the Counting House's vaults",
                "open the gates of the Counting House's checkpoint",
                "beat the guards of the Counting House's vaults",
                "read Mystic Carrion's letter",
                "give Mystic Carrion's door its word",
                "put Mystic Carrion in his grave",
                "read what Mystic Carrion drew of his jars",
                // (It lies in Carrion's lair. Ahead of the line, it had the party out of there again 44 m short of his drawings, and the long rest on the way raised him, 2026-12-27.)
                "take the forsaken skull from the sewers",
                "set the forsaken skull on its skeleton",
                "open the wardrobe that Thrumbo hides in",
                "have Thrumbo bring up Carrion's heart",
                "break the jar with Carrion's heart",
                "lay Mystic Carrion to rest for good",
                "open Carrion's gilded chest",
                "take the Torch of Revocation from Carrion's chest",
                "bring Jaheira home to her children",
                "take the infernal iron out of the Guild's crate",
                "take the infernal iron from the dock's cellar",
                // (Ahead of the line for what they pay: five thousand points short of the last level, the party went for a clown's bones, 2026-12-29.)
                "talk Aelis Siryasius down in the sewers",
                "stop the Bhaalists who shoot at refugees",
                "visit the graves of Karlach's parents",
                "find the waypoint Basilisk Gate",
                "find the waypoint Lower City Central Wall",
                "find the waypoint Baldur's Gate",
                "find the waypoint Grey Harbour Docks",
                "find the waypoint Heapside Strand",
                "take Dribbles' pelvis from the empty lodging",
                "take Dribbles' arm from Peartree's cellar",
            ],
        }],
        elsewhere: &[],
        after: &[
            ("take the parasites of the foundry's shipment", "see through the trunks on the foundry's ship"),
            ("take the piece that praises the party off the press's shelf", "meet the gremlin in the Baldur's Mouth's press"),
            ("load the press with the piece that praises the party", "take the piece that praises the party off the press's shelf"),
            ("tell the Mortarch of Nina", "hear what Nina Dortmell is at in the graveyard"),
            ("hear the Mortarch and Nina out", "tell the Mortarch of Nina"),
            ("open the gates of the Counting House's checkpoint", "show the pass before the Counting House's vaults"),
            ("give Mystic Carrion's door its word", "read Mystic Carrion's letter"),
            ("put Mystic Carrion in his grave", "give Mystic Carrion's door its word"),
            ("open Carrion's gilded chest", "put Mystic Carrion in his grave"),
            ("take the forsaken skull from the sewers", "read what Mystic Carrion drew of his jars"),
            ("set the forsaken skull on its skeleton", "take the forsaken skull from the sewers"),
            ("take the Torch of Revocation from Carrion's chest", "open Carrion's gilded chest"),
            ("take Dribbles' arm from Peartree's cellar", "break the boards of Peartree's house"),
        ],
        course: THROUGH_THE_CITY,
    },
];

/// Where in `line` the step `name` stands.
fn place(line: &[(usize, &'static Objective)], name: &str) -> Option<usize> {
    line.iter().position(|(_, o)| o.name == name)
}

/// The round over `level`, for a campaign played for its quests; the others go by the line.
pub(in crate::play::story::walkthrough) fn over(lead: Lead, level: &str) -> Option<&'static Round> {
    ROUNDS.iter().find(|round| lead.quests && round.level == level)
}

impl Leg {
    /// Whether the step called `name` is moved to the round's place in the line.
    fn moves(&self, name: &str) -> bool {
        self.steps.contains(&name) || self.stretches.iter().any(|stretch| stretch.iter().any(|m| m.name == name))
    }
}

impl Round {
    /// Whether the step called `name` is of one of the rounds.
    fn moves(&self, name: &str) -> bool {
        self.legs.iter().any(|leg| leg.moves(name))
    }

    /// Whether `o` is a stop of a round.
    pub(in crate::play::story::walkthrough) fn stops_at(&self, o: &Objective) -> bool {
        o.level == self.level && self.moves(o.name) && !self.elsewhere.contains(&o.name)
    }

    /// The land's `line` with each round's steps and each haul's stretches moved to their place, each step with its own place in the line still.
    pub(in crate::play::story::walkthrough) fn ordered(&self, line: Vec<(usize, &'static Objective)>) -> Vec<(usize, &'static Objective)> {
        let gathered = self.legs.iter().fold(line, |line, leg| {
            let (mut moved, mut rest): (Vec<_>, Vec<_>) = line.into_iter().partition(|(_, o)| leg.moves(o.name));
            // (What lies nowhere comes after every stop: the stops are gathered up to the first step that is none. With Arabella to be told in the camp in the middle of them, the toll collector,
            // the brewer, the ledger and Rolan were on no round, and the party walked out of Reithwin past their doors, 2026-12-29.)
            moved.sort_by_key(|(_, o)| self.elsewhere.contains(&o.name));
            let at = rest.iter().position(|(_, o)| o.name == leg.before).unwrap_or(rest.len());
            rest.splice(at..at, moved);
            rest
        });
        self.course.iter().fold(gathered, |mut line, haul| {
            let mut moved = Vec::new();
            for (first, last) in haul.stretches {
                if let (Some(a), Some(b)) = (place(&line, first), place(&line, last)) {
                    if a <= b {
                        moved.extend(line.drain(a..=b));
                    }
                }
            }
            let at = place(&line, haul.before).unwrap_or(line.len());
            line.splice(at..at, moved);
            line
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::MAIN_LINE;
    use super::*;

    /// The land's line, each step with its place in the whole.
    fn line(level: &str) -> Vec<(usize, &'static Objective)> {
        MAIN_LINE.iter().enumerate().filter(|(_, o)| o.level == level).collect()
    }

    #[test]
    fn what_lies_nowhere_is_done_after_every_stop() {
        for round in &ROUNDS {
            let ordered = round.ordered(line(round.level));
            for leg in round.legs {
                // (But for a step the land's course takes on to a later place.)
                let taken_on = |name: &str| round.course.iter().flat_map(|haul| haul.stretches).any(|(first, last)| *first == name || *last == name);
                let of_it: Vec<bool> = ordered.iter().filter(|(_, o)| leg.moves(o.name) && !taken_on(o.name)).map(|(_, o)| round.elsewhere.contains(&o.name)).collect();
                assert!(of_it.is_sorted(), "{}: {of_it:?}", leg.before);
            }
        }
    }

    #[test]
    fn every_step_a_round_names_is_one_of_its_land_s() {
        for round in &ROUNDS {
            let of = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
            for leg in round.legs {
                assert!(of(leg.before).level == round.level && !round.moves(leg.before), "{}", leg.before);
            }
            for name in round.legs.iter().flat_map(|leg| leg.steps).chain(round.elsewhere).chain(round.after.iter().flat_map(|(a, b)| [a, b])) {
                assert!(of(name).level == round.level && round.moves(name), "{name}: of the round");
            }
        }
    }

    #[test]
    fn a_round_loses_no_step_and_stands_where_it_is_to() {
        for round in &ROUNDS {
            let (before, after) = (line(round.level), round.ordered(line(round.level)));
            assert_eq!(before.len(), after.len());
            assert!(after.iter().all(|(i, o)| MAIN_LINE[*i].name == o.name), "each with its own place in the line");
            let at = |name: &str| after.iter().position(|(_, o)| o.name == name).expect("in the line");
            for leg in round.legs {
                assert!(after.iter().filter(|(_, o)| leg.moves(o.name)).all(|(_, o)| at(o.name) < at(leg.before)), "before {}", leg.before);
            }
            // (Nor does a step stand before the one it builds on once both are where they are done: the planner would find it waiting for ever.)
            assert!(round.after.iter().all(|(step, first)| at(first) < at(step) || round.legs.iter().any(|leg| leg.moves(step) && leg.moves(first))));
        }
    }

    #[test]
    fn a_course_takes_each_stretch_whole_and_in_its_order() {
        for round in &ROUNDS {
            let (before, after) = (line(round.level), round.ordered(line(round.level)));
            for haul in round.course {
                let mut last_end = None;
                for (first, last) in haul.stretches {
                    let (a, b) = (place(&before, first).unwrap_or_else(|| panic!("{first}")), place(&before, last).unwrap_or_else(|| panic!("{last}")));
                    let (from, to) = (place(&after, first).expect("in it"), place(&after, last).expect("in it"));
                    assert!(a <= b && from <= to && last_end.is_none_or(|end| end + 1 == from), "{first}: straight after the stretch before it");
                    last_end = Some(to);
                }
                assert_eq!(last_end.map(|end| end + 1), place(&after, haul.before), "and the last of them straight before {}", haul.before);
            }
        }
    }

    #[test]
    fn the_city_is_gone_through_once() {
        let city = over(Lead { quests: true, ..Lead::default() }, "CTY_Main_A").expect("it has a round").ordered(line("CTY_Main_A"));
        let at = |name: &str| place(&city, name).unwrap_or_else(|| panic!("{name}: in the city's line"));
        let way = [
            "go down into the Elfsong's cellar",
            "open the Elfsong's wine cask",
            "fight the githyanki behind the Elfsong's wine cask",
            "look about the hall of the Emperor's hideout",
            "take Balduran's old sword from the Emperor's hideout",
            "come back up from the Elfsong's cellar",
            "tell the Elfsong's cook that his rats are dead",
            "buy from the Lower City's shops",
            "take Sarevok's amulet",
            "break Valeria's chain",
            "ask Minsc along",
            "stand by the Guild against the Zhentarim",
            "grow to level 12 for Bhaal's temple",
            "open Bhaal's temple with the amulet",
            "kill Orin",
            "fight Viconia for Shadowheart",
            "take the submersible to the Iron Throne",
            "free the Foundry's workroom",
            "take Dribbles' foot from Rainforest's cellar",
            "take the Annals of Karsus",
            "leave Ramazith's Tower",
            "tell Dame Aylin of Lorroakan",
            "strike Lorroakan down in his tower",
            "beat Cazador into his coffin",
            "tell the Gur that Cazador is dead",
            "walk what is left of the Lower City",
            "go back to Wyrm's Rock for Gortash",
            "beat Raphael",
            "stock up for the brain",
            "show Mol the contract she signed with Raphael",
            "show Voss the Orphic Hammer",
            "see Karlach off, who never got home",
            "take the boat to the Morphic Pool",
        ];
        assert!(way.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{:?}", way.map(|name| (at(name), name)));
        // (Nor is a way out of a place taken for one long past because a step of a later place was done before it.)
        assert!(city.iter().any(|(_, o)| o.passage && !o.hurried));
    }

    #[test]
    fn only_a_campaign_played_for_its_quests_makes_rounds() {
        assert!(over(Lead::default(), "SCL_Main_A").is_none());
        assert!(over(Lead { quests: true, ..Lead::default() }, "SCL_Main_A").is_some() && over(Lead { quests: true, ..Lead::default() }, "WLD_Main_A").is_none());
    }
}
