//! The rounds over the lands past the first act's: which of a land's errands are gathered and done in one walk through them all, not one after the other as the line names them.
//!
//! The first act's land has had such a round since 2026-12-24 (`act1::nearest`); every other was gone through in the line's order, which names its errands quest by quest: over the
//! shadow-cursed lands that is a walk of eighteen kilometres, from the House of Healing to the Masons' cellar and back past the same doors ("there are a lot of wasted movements and i want
//! all of these to be fixed", the user, 2026-12-25). So the errands of a land that nothing of the story hangs on are drawn together here, before the hunts over it, and `act1::nearest`
//! takes the first of the shortest round through those that can be done.

use super::super::city::urge::Lead;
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
}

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
            stretches: &[act2::side::LINE, branches::orchid::ON_THE_LINE],
            steps: &["face the toll collector of Reithwin", "hear He Who Was out", "take the Harpers' ledger from The Waning Moon", "hand He Who Was the ledger and judge Madeline"],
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
        ],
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
                    "buy from the circus's traders",
                    "go on stage for the circus's clown",
                    "tell the ringmaster of her clown",
                    "dig behind the circus's stage",
                    "take the rat's note out of the chest",
                    "read the rat's note",
                    "talk Popper out of Dribbles' hand",
                    "take on the search for the postmaster's letters",
                    "take the first of the missing letters",
                    "take the second of the missing letters",
                    "hand the postmaster his letters",
                    "find the key to Arfur's chest",
                    "take the letter out of Arfur's chest",
                    "read the letter from Arfur's cellar",
                    "have Manip Nestor let the party into the barn",
                    "look at the toys in the refugees' barn",
                    "have Arfur let the refugees stay in his house",
                    "take Dribbles' torso from under the Open Hand",
                    "buy from Rivington's traders",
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
                ],
            },
        ],
        elsewhere: &[],
        after: &[
            ("take the parasites aboard the smugglers' ship", "take the smugglers' parasite at Rivington's beach"),
            ("buy from the circus's traders", "be let into the circus"),
            ("go on stage for the circus's clown", "be let into the circus"),
            ("tell the ringmaster of her clown", "go on stage for the circus's clown"),
            ("dig behind the circus's stage", "tell the ringmaster of her clown"),
            ("take the first of the missing letters", "take on the search for the postmaster's letters"),
            ("take the second of the missing letters", "take on the search for the postmaster's letters"),
            ("hand the postmaster his letters", "take the first of the missing letters"),
            ("hand the postmaster his letters", "take the second of the missing letters"),
            ("look at the toys in the refugees' barn", "have Manip Nestor let the party into the barn"),
            ("have Arfur let the refugees stay in his house", "look at the toys in the refugees' barn"),
            ("go through the wardrobe in the flophouse", "climb the flophouse's ladder to its top floor"),
        ],
    },
    // (The Lower City's streets, once its shops are seen to and before the murderers are gone after: what asks for no level and no other quest. Its stretches that hang together in one place,
    // the sewers to the Stone Lord, the Sorcerous Vault, Szarr Palace, the House of Hope, stay whole in the line.)
    Round {
        level: "CTY_Main_A",
        legs: &[Leg {
            before: "take the murderers' list from Rainforest's home",
            stretches: &[],
            steps: &[
                "free Volo from the mob at the docks",
                "see through the trunks on the foundry's ship",
                "take the parasites of the foundry's shipment",
                "take the parasite from the Lodge",
                "take the parasite from Sorcerous Sundries",
                "take the parasite from the Counting House's sixth vault",
                "take the parasite from the laboratory under Crimson Draughts",
                "hear what Nina Dortmell is at in the graveyard",
                "tell the Mortarch of Nina",
                "hear the Mortarch and Nina out",
                "break the boards of Crimson Draughts",
                "break the other boards of Crimson Draughts",
                "break the boards of Peartree's house",
                "meet the gremlin in the Baldur's Mouth's press",
                "walk into the Bhaalists' ambush in Bloomridge Park",
                "open the Elfsong's wine cask",
                "fight the githyanki behind the Elfsong's wine cask",
                "take Balduran's old sword from the Emperor's hideout",
                "tell the Elfsong's cook that his rats are dead",
                "win a pass to the Counting House's vaults",
                "show the pass at the Counting House's stairs",
                "show the pass before the Counting House's vaults",
                "open the gates of the Counting House's checkpoint",
                "beat the guards of the Counting House's vaults",
                "read Mystic Carrion's letter",
                "give Mystic Carrion's door its word",
                "put Mystic Carrion in his grave",
                "read what Mystic Carrion drew of his jars",
                "have Thrumbo bring up Carrion's heart",
                "break the jar with Carrion's heart",
                "open Carrion's gilded chest",
                "take the Torch of Revocation from Carrion's chest",
                "bring Jaheira home to her children",
                "take the infernal iron out of the Guild's crate",
                "take the infernal iron from the dock's cellar",
                "visit the graves of Karlach's parents",
                "find the waypoint Basilisk Gate",
                "find the waypoint Lower City Central Wall",
                "find the waypoint Baldur's Gate",
                "find the waypoint Grey Harbour Docks",
                "find the waypoint Heapside Strand",
                "take Dribbles' pelvis from the empty lodging",
                "take Dribbles' arm from Peartree's cellar",
                "take Dribbles' leg from Lavernica's cellar",
                "take Dribbles' head from the hanged by the ruins",
            ],
        }],
        elsewhere: &[],
        after: &[
            ("take the parasites of the foundry's shipment", "see through the trunks on the foundry's ship"),
            ("tell the Mortarch of Nina", "hear what Nina Dortmell is at in the graveyard"),
            ("hear the Mortarch and Nina out", "tell the Mortarch of Nina"),
            ("fight the githyanki behind the Elfsong's wine cask", "open the Elfsong's wine cask"),
            ("take Balduran's old sword from the Emperor's hideout", "fight the githyanki behind the Elfsong's wine cask"),
            ("tell the Elfsong's cook that his rats are dead", "open the Elfsong's wine cask"),
            ("open the gates of the Counting House's checkpoint", "show the pass before the Counting House's vaults"),
            ("give Mystic Carrion's door its word", "read Mystic Carrion's letter"),
            ("put Mystic Carrion in his grave", "give Mystic Carrion's door its word"),
            ("open Carrion's gilded chest", "put Mystic Carrion in his grave"),
            ("take the Torch of Revocation from Carrion's chest", "open Carrion's gilded chest"),
            ("take Dribbles' arm from Peartree's cellar", "break the boards of Peartree's house"),
        ],
    },
];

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

    /// The land's `line` with each round's steps moved to its place, each with its own place in the line still.
    pub(in crate::play::story::walkthrough) fn ordered(&self, line: Vec<(usize, &'static Objective)>) -> Vec<(usize, &'static Objective)> {
        self.legs.iter().fold(line, |line, leg| {
            let (moved, mut rest): (Vec<_>, Vec<_>) = line.into_iter().partition(|(_, o)| leg.moves(o.name));
            let at = rest.iter().position(|(_, o)| o.name == leg.before).unwrap_or(rest.len());
            rest.splice(at..at, moved);
            rest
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
    fn only_a_campaign_played_for_its_quests_makes_rounds() {
        assert!(over(Lead::default(), "SCL_Main_A").is_none());
        assert!(over(Lead { quests: true, ..Lead::default() }, "SCL_Main_A").is_some() && over(Lead { quests: true, ..Lead::default() }, "WLD_Main_A").is_none());
    }
}
