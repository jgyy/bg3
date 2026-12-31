# bg3bot

A bot that plays Baldur's Gate 3 (the native Linux build, through Steam) from a new game towards the end credits.
The bot is Rust (`src/`); inside the game it works through a bridge, a Rust library preloaded into the game
(`bridge/`). The old Stardew Valley bot it was rewritten from lives in `sdv/` until it is deleted.

## How it works

**The bridge** (`bridge/`, `libbg3bridge.so`, preloaded with `LD_PRELOAD` only into the `bg3` process) hooks:

- **Osiris**, the game's story engine (`libOsiris.so`): it learns every built-in call, query and event, hears every
  story event (`TurnStarted`, `DialogStarted`, `LevelGameplayStarted` ...) into a ring buffer, and runs calls and
  queries for the bot on the story's own thread (a timer tick keeps it coming back);
- **SDL** (the game's window and input): it feeds keys and mouse clicks to the game, counts frames, and keeps the
  game from noticing it lost the focus;
- **Noesis** (the game's UI): it reads the UI tree (widgets, buttons, texts, lists) on the UI thread and clicks,
  selects and types through the controls' own methods;
- **the clocks** (`clock_gettime`, `gettimeofday`): the game paces itself by the wall clock, so running every clock
  faster runs the game faster (`--speed`, 2x by default; the bot sets normal speed while a cutscene or a
  conversation plays, and the game's speed again a moment after). A fast clock runs ahead of the real one, so the waits the
  game makes *until* a time (`pthread_cond_timedwait`, `sem_timedwait` and their kin) are handed the real time at
  which the game's clock will show it; left as they were, each such wait lasted as long as the game had been running
  (a loading screen at 0% for minutes, a "verifying mods" step that never seemed to end).

It answers the bot over HTTP on `127.0.0.1:15541` (`/osi`, `/osi/batch`, `/events`, `/ui/tree`, `/ui/act`, `/input`,
`/configure`, and `/resources`, which spends a character's spell slots and the like by the engine's own function, so that
the HUD shows them empty and a save holds what is left).

**The bot** (`src/`) runs a loop of steps (`play/`): read the new story events into what it knows (`state`), read the
screen, and do one thing:

- the screens around the game (`menus`): splash, main menu (Continue, or New Game with `--new-game`), Explorer
  difficulty, the default character, pop-ups, rewards (where one asks which thing to take, the most valuable) and
  questions (yes only to what the bot asked for: a journey, a rest),
  the game over (the last quicksave by its key, older saves through the Load list after repeated falls; with the whole
  party down in a fight the quicksave is loaded at once, not after the death scenes);
- gives no order in the moment a hatch, a ladder or a journey sets the party down elsewhere (an order then cut the passage off and left the screen black
  for good); a fade that stays all the same is lifted by the game's own call after ten seconds, and after twenty-five the newest save from before it is loaded;
- dialogs (`dialog`): skip lines, roll the dice, pick answers (an answer clicked is not clicked again while the list
  is still on its way off the screen; a talk with nothing left but jail or blows is taken back, once), (the walkthrough's wishes, kindness to an animal and
  a promise of help, which takes the quest on, else a way out of a conversation it wants nothing from; never send a
  companion away). The game shows a conversation only to the one
  in it: when somebody speaks to a companion in passing, the bot selects that companion and answers (left
  unanswered, the companion cannot move and the party can leave for nowhere); a roll that offers the cleric's guidance
  has it added through the roll window's "Add Bonus" before the die is clicked;
- fights (`combat/`): on each party member's turn what a player's turn holds and no more: one action (the story's
  need, a downed ally helped up, a spell that takes enemies out of the fight, else a strike at the enemy the party
  focuses on: whoever was seen to raise the fallen first, then the one the walkthrough names as the fight's leader,
  else the weakest in reach; walked right up to before a blow), one bonus action (healing word, rage,
  spiritual weapon, second wind, a berserker's frenzied strike), the metres the game allows (a dash when they do not
  reach), then the turn is ended (a member who is down has its turn ended too, once the others it shares the turn
  with have ended theirs: the game waits for it like anybody's). Where the walkthrough wants somebody knocked out, not
  killed (Minthara, a companion to be), the party strikes with non-lethal blows, its melee weapons drawn first, and no
  spell or shot is ever aimed at, or lands on, that one (only a melee blow spares); once down it is left alone. The
  story's calls the bot acts through cost a character nothing in the engine's
  books, so the bot keeps a player's books itself (`combat/budget`): what each spell costs is read from the game's
  own data, and the spell slots, rages and once-a-rest abilities spent are kept in `memory.json` until the rest that
  brings them back (a save loaded takes the books back to what they were when that save was made, older ones too).
  One whom the walkthrough keeps alive and who is held helpless (the caged Nightsong in the fight with Ketheric) is
  freed with a helping hand by the member nearest, at a dash, reaching up from below or jumping up where no walk leads; so is
  a captive the fight's own plan names (Volo on his powder cart: `combat::plans::CAPTIVES`);
- the story (`story/`): the walkthrough's objectives in order (`walkthrough`: use the Nautiloid's helm, recruit
  every origin companion (Shadowheart, Lae'zel, Gale and Astarion at the crash site, Wyll in the grove once the
  goblin raid is driven off, Karlach by the river once the false paladins who hunt her have fallen: with the party
  full they are sent to its camp), befriend the courier's dog, free the child the druids hold (before anything
  changes the grove: a persuasion roll lost to the snake is taken back), gain experience, take the road to the
  Mountain Pass ...; the owlbear is slain so that its cub comes to the camp). **No stage is entered below its level**:
  the party is level 2 inside the grove, 3 for the Risen Road, 4 at the goblin camp, 5 for the Mountain Pass, 6 for
  the second act, 7 for the Shadowfell, 8 for Moonrise, 9 for the third act, 10 for the Lower City, 11 for the Murder
  Tribunal and 12 for Bhaal's temple and the brain (`STAGES` in `walkthrough/mod.rs`'s tests; a hunt grows the party
  first, and runs until no prey is left; where nothing is left to gain, all that was given up
  on that level, let be or kept off is taken up again where the party stands, its side matters, hunts, locks and cellars, and
  the foes it fell to; the user's rule of 2026-12-10, which loaded older saves for it until these had only undone what was won
  since, 2026-12-16; after three times the stage is entered short, with a warning in the log),
  **exploring** each level before the story goes on (`explore`): where a guide's places are known (`story/guide/`:
  chests, people, quests, secrets, books, levers and ways in from bg3.wiki, by their in-game map coordinates), those are
  walked to first, then every part of the walkable ground not seen on the way (not once every one of the party stands at level 12, the top: the ground earns nothing then, and neither does a hunt for
  stragglers, so only a guide's places and the areas not yet set foot in are gone to). The nearest unseen by the walk first, one area of a guide
  finished before the next, none more than 350 m off by every way, clear of what is too strong yet; loose things
  worth carrying, food and gold and the like, are picked up on the way, `loot/loose`; a pass that has found little new
  ground for a quarter of an hour, or whose last three walks brought none, is left for a later one (the quest markers,
  waypoints, levers and what was passed by are seen to first); where the nearest unseen ground is a long walk and a
  waypoint lies much nearer it, the party travels there by the map first. How near a walk has got is told by what is
  left of its way, not by the straight line, which grows on the way to a door that leads elsewhere),
  hunting the enemies the party can be expected to beat, for experience (`hunt`: the rounds the party needs to
  strike a group down against what the group strikes for meanwhile; a harder fight before the hunt is given up; the
  party gathers before it walks into the enemy's sight; a hunt keeps to the prey it chose while that stands, leaves
  groups three levels and more beneath the party alone, and where the walkthrough keeps it to one part of a level
  it goes nowhere by the map), levels
  and rests (`upkeep`: short rest, then long rest in camp, leave camp; a long rest first when an objective leads
  into a hard fight and the party is worn, and once more when a fight on the way there leaves the casters under half
  their spell slots; where the game allows no rest, potions and healing spells instead), and
  walking (`travel`). Where the walkthrough names an outcome as
  beyond mending (a failed roll that turns a talk into a fight the party cannot win), the bot loads the last save
  and tries again, as a player does, and gives the objective up after ten tries (the time an objective is given up
  after counts no fight and no loading). Out of harm's way it saves every few minutes; where a fight went badly is
  remembered and kept clear of until the party is stronger. A party member who falls for good is raised with a scroll of revivify
  when a living member carries one (read from beside the body), else by Withers for gold, else an older save is
  loaded; a save that opens in a fight already lost is skipped for the one before it.

**The whole company stays** (the user's rule, 2026-12-16). Astarion, Gale, Karlach, Lae'zel, Shadowheart, Wyll, Halsin,
Jaheira, Minsc and Minthara are to be alive, loyal and with the party to the end, and Withers, Volo, Scratch, the owlbear
cub, Boo, Arabella, Isobel, the Nightsong and the rest of the camp alive (`story/company.rs` looks, `play/rollback.rs`
loads). One found dead who was seen alive, one whose team flag the story has cleared (every way a companion leaves for good
goes through it), one who turned on the party, one whose fate is sealed (Karlach's engine burnt out, Gale blown up), or
one whose approval has sunk to where they leave (-50) loads an older save: the newest first, then further and further back while
they are lost in it too, up to thirty-three back, and no save is made meanwhile. Saves gone back past are laid aside and never
loaded again. What is known of the company is kept in `memory.json`, so a bot started again misses nobody. Once the brain
is beaten, the story's own partings are let be. Karlach, left behind in the
first act's lands, is gone back for by the map from the second.

**Every area, each at its level** (the user's rule, 2026-12-14). The game gives 99 areas a level of their own
(`Public/*/Levelmaps/AreaLevelOverrides.lsx`; bg3.wiki's "Area level": the crash site 1, the Underdark 4, Grymforge 5, the
Lower City 10, Bhaal's temple 12): what a creature felled or a quest's step done there is worth is that level's. The table
is in the code with the places each holds (`story/explore/areas/table.rs`, checked against the game's own files by a test),
and each area's bounds are read from the levels' triggers (`Stats_...` in `Triggers/_merged.lsf`: boxes, flat shapes and
balls, 112 of them, each naming its entry of the table; `map::areas`). Where the host stands is looked at every second, and
each area stood in for the first time is kept with the party's level then (`memory.json`: `areas`; what was walked before
this was kept is told by the ground the explorer had seen). **The party sets foot in every one of them**: while a land is
explored, the nearest area not stood in yet is walked into first, by the map's way to a tile of its ground, from a waypoint
where no walk leads there from where the party stands (`areas::order`), or, where the traps known of at the foot of its
ladder cut all its ground off, by the map's way to that ladder's foot, for them to be made safe from there (`ways_in`); one
no way leads into is told in the log (`no way into ...`, with each door into it, how that door stands, and what the ways are
kept off about it: a key, a lever, a boat or a word of passage is then to be taught to the walkthrough) and tried again later.
**None is entered below its level**: ground in an area above the party's level is no ground to explore, hunt, loot, trade
or talk on (`areas::beyond`); the story's own steps keep their gates (`STAGES`). **No point of no return is passed with an
area behind it owed** (`areas/gate.rs`): the pool to the Shadowfell locks the first act's lands (`Act2_General.txt`), the
road to Baldur's Gate the second act's, the boat to the Morphic Pool the city; before each, what is owed in a land still
open sends the party back (everything given up there taken up again, the journey to the first act's lands with it), what
is owed in a land closed since loads the save kept from before it closed (`memory.json`: `saves_before`; twice at most),
and where every way was tried of late the gate holds and says so, until a way is taught. A save is loaded by its number
through the Load list (`bg3bot load --quicksave 445`), wherever it stands in it. The campsites are had by camping where
each is the camp (kept as they are come to; they hold no gate yet). So the run of 2026-12-14 went back from the second
act's end to the last save before the pool (the owlbear's cave, the hag's swamp and lair, the Festering Cove, the rafts
and Grymforge had never been stood in), and the Selûnite outpost's moonstone, whose statues' beams drove the party off the
Underdark's waypoint by the map every time, is shot out first by whoever knows a cantrip (`break the moonstone of the
Selûnite outpost`: the harm of the place is stood while that is done).

**Never in a cell** (the user's rule, 2026-12-15). No answer that gives the party over is ever given (`dialog::SURRENDERS`: every
wording the game's own text has, "Consent to arrest." to "Let him arrest you."); a talk with nothing else left but blows is
taken back by the last save, and so is an imprisonment that came about all the same (the story's flag on each member,
`Player::never_jailed`). What leads to one is kept out of: the level's triggers named `...Trespass...` are its guarded ground
(`map::zones::guarded`). In Baldur's Gate, whose guards jail whoever they catch, nothing in such a box is explored, looted,
picked or disarmed (disarming a trap there is a crime of its own); elsewhere a box is left once a guard there has warned the
party (`story/explore/limits.rs`). None of the 99 areas lies wholly in one, and the walkthrough's own steps go in where the
story lets them. The drawbridge of Wyrm's Rock is passed so without a roll: the coronation pass from the bath in Sharess'
Caress is taken first and shown to the guard.

**Whoever wants a word is heard**, in camp before the party sleeps or leaves: the story tags who wears a "!" over the head
(`talkers::MARKED`), which is asked of everybody within 90 m of the camp, the map's markers telling only of those some 20 m
off. Somebody who thinks so ill of the party that they only brush it off (an attitude of -45 or less) is first given what the
party has no use for, through the trade's window (`trade/gift.rs`).

**No waits of the bot's own making.** The game's story answers a question in a fraction of a millisecond, but only when it
comes by, once a frame; after an answer it stays a moment for the next question. So what is to be known of many things is asked
in one batch, and a batch of thousands goes out as several requests side by side (`Bridge::batch`): one after another, each
missed the game by a moment and waited a frame. A step that takes long is told of in the log with what it asked and which
batches were slow. The way across a level is searched over flat tables by the cells' numbers (`map/route.rs`: a tenth of a
second for a land of 600,000 cells), and a sale puts a handful of things into the offer at a time. A walk ordered while another
is under way is added behind it by the engine, so the old one is ended first (`bridge/walks.rs`).

**Walking is a player's walking.** The engine walks a character up to about 56 m; a farther order, or one to a spot
it has no path to, moves the character there at once, so no order goes farther than a 20 m hop along ground known to
be walkable. The bot never teleports anyone, and whatever is done at arm's length (a talk, in camp too, a lever, a chest, a
body to loot, a fallen friend to help up, a blow) is walked right up to first. The host walks on without a stop: the next hop is ordered as it nears
the end of the one under way, and the party is seen to (rests, loot, stragglers) every few seconds while it walks,
with everything that takes asked of the game in one request. Nobody is walked away from: the moment anybody trails more
than 12 m behind, the host stops, waits for them to follow, calls them, and goes back for one who does not come. A long
walk is begun from the waypoint nearest its end where that saves much; a side matter no walk comes near, from here or
from any waypoint found, is left at once. Between regions it travels as a player does, by the
exits and, to a waypoint it has found, by the map. A spot felt out where no map says how is never much higher or
lower than stairs would climb: the engine's own search for ground answers inside buildings at any height, and a walk
ordered to such a spot put the walker on a roof at once.

**Pockets.** A walker that reaches hardly any ground (a ledge a failed jump left it on), or has no walk to a waypoint
and back (below a drop), gets out by the map before anything is given up for want of a way: a whole land was once taken
to be explored and hunted out from such a ledge.

**The map** (`src/map/`) is the game's own, read from its packages (`Data/*.pak`) as a player reads the map: each
level's walkability grid (`Ai/aigrid.data`: half-metre cells with their floor heights, several floors where decks lie
over one another) and its objects (`Items/_merged.lsf`: doors and ladders among them). The way to a target is an A*
search over the grid's cells; the host walks it hop by hop, opens a closed door on it, climbs a ladder where no walk
joins two floors, and jumps where a void no wider than a jump parts the ground (a broken bridge: the grid tells a void
from a wall), over what lies low across a floor (rubble: the grid marks it), and up or down a ledge too high to step
where no walk leads round. The way keeps clear of the enemies the party fell to where another is not much longer. A
platform is ridden as a player rides it (the Mountain Pass's cable car: its stuck lever pulled free, a try of
strength for each party member with the cleric's guidance, then everybody aboard before the host pulls the lever on
it: aboard is standing on the platform itself, as the game tells; nobody is ordered anywhere while it moves). Where a level has no map the walking feels its way instead, by asking the engine which spots a
character can stand on (in hops around dead ends, clear of chasms).

The map also knows **where the story kills**: the level's triggers (`Triggers/_merged.lsf`) named `...DeathTrigger...`
are boxes and flat shapes whose ground is taken off the grid, whose edges the way keeps off, and through which no jump
goes (`src/map/zones.rs`). That is all the Gauntlet of Shar's Faith-Leap trial is: a hall whose floor is deadly but
for the unseen path, and whose air is deadly to whoever jumps. By such a space only the map's way is walked, ground
the engine's own walking shuns (flag `0x40`: a platform's rim) is crossed cell by cell (a walk ordered straight
across it was led round it, over the deadly floor), and the host goes alone: those who follow take the engine's way.
Secret doors and walls that stand shut, and the plates and pits that set off traps, are kept off too.
A door the story slides aside for good (the bookcase over the Murder Tribunal's cellar) is told by the spot it slides to
(`chart::doors::SLIDES`): the game never calls it open, and a bot started after it had slid took it for a shut one.

No jump is planned or ordered that the jumper could not make itself: the game lets a character jump 4.5 m and a
metre for each point of its strength modifier, half of that under a heavy pack and not at all under a heavier one,
and the story's order to jump is carried out whatever the jumper could do (it is then set down where it was told to
land, at once: nothing a player does). The way is planned for the walker's own reach.

A way that ends well short of its target (ten metres and more) is cut before its first drop down: it only gets nearer by it, and nothing leads back up from a walled yard. A drop off a ledge is jumped down where the lower floor lies right past the ledge's lip (up to 3.2 m: the way into the
orthon's lair), and a hunt whose prey no walk leads to from where the party stands tries the region's other waypoints
before it leaves the prey. What is beyond the party for now is left until it is stronger (the orthon and his gem, below
level 6): the walkthrough's objectives can wait on the party's level.

The top byte of a grid cell's flags is its surface's kind; only deep water (`0x19`) cannot be stood on (asked of the
game), so the mud and shallows of the wetlands are ground. A patch's filler cells (written at world height 0) are no
walls to a jump where real geometry lies at the same place. No jump goes over deep water, and a jump over a drop is no
longer than the weakest linked follower can make (with a metre to spare): a companion drowned following the host over a
ravine. The few ways that lead only over deep water are listed by hand (`chart::ladders::DROPS`: the drop into the
orthon's lair): before one, everybody is unlinked from everybody (a linked companion jumps after the leader from where
it stands, and companions chained together come along when one is linked again), each jumps alone, and nobody is linked
again while no walk joins them to the host. Gaps too wide for the weakest of the party are listed the same way
(`chart::ladders::CROSSINGS`: the broken road to the Risen Road, 4.5 m): crossed one at a time, with the githyanki's
jump or Enhance Leap cast first on whoever cannot make it, while a caster still stands beside them; one nobody can help
over waits where it is. Out of a fight whoever has the tadpoles' flight flies over any gap its own jump is too short for, up to 16 m
(`chart::climbing::flies`): it costs nothing there.

**Long ways down** (`src/map/falls.rs`): under Feather Fall (the Shadowfell, whose floating rocks are made for it) the
way goes down by jumps of up to 45 m, as far across as the game's high-ground range extension gives (a metre for each
metre fallen; a little less is asked). They are made one at a time, the companions unlinked first (a linked one jumps
after the leader on its own, from wherever it stands, and may fall short: one died so), each to a spot with room all
round that nobody stands on; the leader waits at every drop until everyone is down, and each is linked again as soon
as it is on the leader's ledge: the party is parted only where there is no other way. A jump the game refuses (onto a
spot something stands on) is tried onto another. Where the map says no fast travel is to be had (the Shadowfell too),
none is tried for five seconds, then three times as long each time it says so again, up to sixteen minutes (a fight bars it
for a moment only).

**Blows from where one stands.** The story's order to strike or cast lets the engine walk the character up
first, and the engine refuses the order outright when it finds no walk to plan (allies crowding one enemy, a
stair), even for a character well within reach: one blow in five was lost so. The bot walks its characters into
reach itself and orders the blow or the spell from where they stand, with the engine's walk-up only as the second
try. Who fights with a weapon and cannot get to an enemy this turn shoots with the bow or crossbow it carries
(twice, with the extra attack) rather than cast a cantrip with a mind it has little of. A reaction the game offers
that costs nothing (a barbarian's reckless attack after a miss) is taken; any other is declined. A spell
counterspelled is spent, as a player's would be, never cast again for free. Whoever in the fight is in the party takes
its turn, a guest the game calls no player (Jaheira at Moonrise) too. In a fight the
walkthrough names a leader for, the cleric commands him to halt turn after turn before anything else, and lays the
objective's wards on whoever is to be kept alive.

**Leaving what cannot be fought, or stood in.** A fight in which nobody of the party has struck at anybody for eight
rounds is walked away from (one goblin with one hit point, up a floor nobody saw into, once held the party in turns
without end). Out of a fight, three direct blows within ten seconds from what is not of the party (a statue's beams, a
turret, mushrooms going off) mark the spot as one to keep clear of until the party is stronger, and the party leaves by
the map (`travel/harm.rs`); no game is saved while it is struck.

**Keeping the party alive** comes before the blows. A healing word (a bonus action) goes to the downed first, then
to whoever is under two fifths of its life (the healer itself under half), then to an ally fighting beside the party,
not of it, down or nearly, while a slot is to spare; a member under two fifths with no healing coming drinks a potion;
one at death's door beside a healer is healed by touch; one killed is raised in the fight by whoever carries a scroll of
revivify and gets to the body (each member carries one). Nobody walks out of an able enemy's reach (its free blow),
and a Guardian of Faith is never walked up to. Where the walkthrough wants someone or something kept whole (Halsin and
his portal), the enemies within five metres of it are struck first, nobody walks farther than nine metres from it,
and no fireball or grenade bursts over it. The party stays together (`combat/closing/party.rs`): nobody walks, dashes or
flies to a spot more than twelve metres (ten against a crowd) from every other member who is up, and one that stands
more than three metres beyond that is walked back along the map's way (a dash first where one turn does not bring it back).

**Area spells, and what a slot is spent on** (`combat/blasts.rs`, `combat/tactics.rs`). Every spell that hurts more than one at a
throw is weighed by what it takes off those it catches, less a little for its slot: fireball, shatter, lightning bolt, ice
storm, flame strike, cone of cold and chain lightning, each by its shape and its damage in the game's data. An evoker's leave his friends
whole (Sculpt Spells), so he throws them into the thick of it; anybody else's catch none of the party. Dear slots (5 and up)
go to big fights; spirit guardians are cast from the highest slot up to 5 against five foes or more; the small spells (blindness, bless,
hold person, spiritual weapon, a guiding bolt) never take more than a slot near their own, and healing from afar is cast on
whoever is at a quarter of their life. What bursts as it falls (a Steel Watcher: 241 points of damage to all beside it) is left to those who strike from afar,
and to the blades only when nothing else stands. A party of which one caster has less than a quarter of its own slots left sleeps before
it goes on, where there is food for three nights. (All of it since the fight with the Counting House's guards, lost on 2026-12-16 with 13 of 32 slots and
Blindness cast from a sixth-level one, and won an hour later in five rounds with nobody down: bg3.wiki/wiki/Counting_House,
/Steel_Watcher_(creature), /Chain_Lightning, /Cone_of_Cold, /Sculpt_Spells, /Spirit_Guardians.)

**Every other skill** (`combat/moves/`). The skills the fights turn on are named in the code, each with when it is for. The rest, some two thousand of
classes, races, feats, weapons and worn things, are read once from the game's own data: how each is rolled, what it hurts, what it lays and on whom, how
wide it falls (`read.rs`), and what a status is worth by what it does (`worth.rs`: a turn lost, two points of armour). In a turn the best a member knows
takes the place of the plain blow, shot or cantrip where it does more than that by more than its slot, die or rest is worth: a cleave, a topple, a
menace, wounds inflicted by touch; at a hard fight's first rounds a shield or a mirror image, somebody called up, a run at one the walk does not reach.
A sorcerer who knows how quickens a second spell a turn while its points last, and makes slots of them when it has none. What cannot be told from the
data (a shape taken on, a place to go to, a reaction) is left, and the reader says why; a skill the game refuses twice is left for the rest of the fight.

**The kit** (`play/combat/kit.rs`). Those who fight with weapons coat their weapon once a fight (a poison, an oil
against the undead), drink a potion of speed at a hard fight (haste's second action is a second attack), throw a
grenade where two enemies or more stand in its burst and none of the party, and read a scroll at an enemy their weapon
does not reach. Out of fights each member drinks an elixir that suits it (a giant's strength, bloodlust or
viciousness for weapons, battlemage's power or peerless focus for casters), lasting until the next long rest.

**Alchemy** (`play/alchemy.rs`). Where the host's pouch holds three of an ingredient, enough for an extract (looked up every three
minutes without a window, and at most every quarter of an hour), the Alchemy panel is opened out of fights and talks: every
ingredient is extracted, the list is filtered to what can be brewed, and each recipe is brewed until its extracts run
out, the healing potions first. What is brewed lands in the selected member's pack and is handed round from there.

**Weapons and the party.** After every looting, and after every game loaded, each party member takes in hand the
best weapon it is proficient with among those the host carries spare and those in its own pack (none the
walkthrough needs as it is: the Spear of Night is carried, not fought with), one to strike
with and one to shoot with (how hard a weapon strikes is read from the game's data); a fighter was found to have
stood through a night of fights with no weapon but a shortbow. Who is in the party is asked of the game (the
story's own companions, and whoever joins later). Gale is given the magic artefact he asks for, one at a time,
through the game's window for the gift (refused over and over he leaves for good).

**Books read.** Every book, note and letter the party carries is opened once and closed again (`loot/books`): some
bring quest steps, and a hundred read are an achievement.

**Packs kept light.** All that the fallen and the chests hold goes to the host, and a host that keeps all of it is
soon laden, then heavily laden: a stroll for a run, no jump, three times the metres for every step of a fight, and
every blow and check rolled twice for the worse (a whole land was played so once: 196 kg in 187 things). So whoever
is laden sends what it has no use for to the camp's chest, as a player's "Send to Camp" does, with no
panel opened for it (`play/pack.rs`): the arms and armour nobody wears, junk, heavy tools; laden still, the heaviest of what is left,
one thing a look (food too: the camp's chest feeds a night's rest like a pack). Gold, potions, scrolls, torches, the
story's own things and whatever the walkthrough takes or looks for stay; one of those found in the camp's chest is
fetched from camp. Before that, what is worth wearing is worn: helmets, cloaks, boots, gloves, amulets and
rings go on whoever has nothing in that place, the dearest first, and a shield on the arm of those who cast from the
back. The healing potions go round too: a member drinks only out of its own pack, so whoever has none is handed one
(by whoever has more than one, or by one who does not use them); so do the potions of speed, coatings and grenades,
to those who fight with weapons.
So do the scrolls of revivify, one each; where the fallen carried them all, one of the living walks up and takes one
off the body.

**Selling.** Below 400 gold the party sells at a trader it passes (or, free to go, one about) what it has no use for:
the game's junk, spare common arms and armour and trinkets, never tools, light, scrolls, potions, food, books, keys,
magic or story things, alchemy's ingredients and extracts, or grenades. Each is double-clicked into the offer (the cells tell which item they hold), balanced, bartered.
Only whoever carries the game's tag for merchants (`TRADER`: 24 in the Lower City) is gone to. The game's `CanTrade` is true of nearly everybody and `ActivateTrade` opens a window with a guard, a goblin or an apprentice
just the same, so a character with fewer than ten things in its pack is no merchant and is not gone to (a sale was tried on
three such, a thousand metres of way each, ending in the game's "Donate these items?"), and the window's own `TraderGold` is
read: a trader with under 40 gold is left at once, and no more is put in the offer than the trader can pay (`PlayerOfferGold`
against `TraderGold`); the question that comes of a little more than that is answered yes, any other of the kind no.

**Foraging.** The chests, crates and packs a level is furnished with that nobody owns, that stand unlocked with
something in them, are walked up to and emptied as a fallen enemy is: those near the host's way as it goes, and all
within a long walk when the party is at a hunt (a party with nothing to eat rests by halves and loses the fights
after). Bait is left alone (an ambush's chest), and so are plain barrels.

**Trading.** The party keeps five nights of camp supplies when it can (200; forty a night). Below two nights' worth, when
the objective leaves it free (a hunt, exploring), or below five when a trader stands by its way, and the purse allows, the host goes to a trader of the land it is in (the Harper quartermaster at Last
Light in the shadow-cursed lands; on any other level the traders found about the host, nearest first, outside ground
the party keeps out of, each asked of its wares and left alone for a while when it sells no supply pack), by the
map's waypoint when that is far, walks right up, opens the trade and buys supply packs as a player does: a double-click on the
pack among the wares, Balance Offer, Barter. (The click is given in the window's own dots, whose number the bridge tells: taken to be 2560 across, every
ware was missed once the game ran at 1920.) Each cell of the window tells which item it holds (it makes 112 cells at
once: for a ware beyond them the list is scrolled), and the price the offer comes to is checked before the barter;
whatever does not add up closes the window and leaves the trader for a while. With a night's supplies to spare,
the party rests whole before a hunt.

**Healing potions** are bought the same way: two a member, four with 3,000 gold and more in the purse. Only what may be sold is counted among a
trader's wares (`IsTradable`): a key in the pack of the Stormshore Tabernacle's keeper put every ware one place off, and her potions were
turned away from seven times. Nobody who is an enemy is gone to.

**A round of the shops** (`Goal::Shop`, `trade/tour.rs`; the user's wish, 2026-12-16: better gear, potions and scrolls from
the shops). Before the Iron Throne, and again before the brain, the party goes round eleven shops of the Lower City, the nearest
first, and buys at each until it holds nothing more worth its gold: healing potions, gear, a fight's kit (scrolls, potions of
speed, elixirs, coatings, arrows, grenades), food; 1,200 gold is kept back. Gear is bought where it does one of the four more good
than what they wear, by the same measure they are dressed by (`story/gear/market.rs`), and put on as soon as the window is shut.
A trade is asked for with the event the game's own button sends (`RequestTrade`): the story stocks a merchant then, once
between two nights. Opened past it, with `ActivateTrade`, the shops stood empty (Dammon had five things instead of 57).

**Climbs and sockets.** Scenery a character climbs (a rock face, the rubble of a fallen floor) is in none of the
files the map reads: the few the walkthrough needs are listed in `chart::CLIMBS`, foot and head, and the route
takes them as it takes a ladder (the walk goes on to the other end and the game's own path takes the climb). An
Ground the files lack but the game walks (a bridge the story puts up, a plank, a log) is found as a gap
between two pieces of the grid, 1.5 to 12 m wide, and is a link only while the game lets a character stand along all of it
(`FindValidPosition` asked every half metre, again every ten minutes: `chart/bridges.rs`); the Sunlit Wetlands' road bridge is one. An
altar's sockets are filled standing at the altar: the game's window for it takes the gems by a drag, and what
the drag ends in (the story told that the gems were set, the gems gone from the pack) is what the bot does.

**Unseen.** Where watchers set back whom they see (the Soft-Step trial's shadows), whoever in the party can veil
itself (pass without trace) goes, alone and hidden, with the game at its own pace: the game is asked which spots of
the hall are lit, and the way keeps to the dark (a stretch of light with no way round is crossed in one step, when no
watcher is near or looks). A potion of invisibility in the walker's pack is drunk first. What a trial needs is in the
walkthrough as it is in the game: the key, the button of the hidden wall, the locked door, then the gem. A prize the
story has not yet brought forth is never taken (the Self-Same trial's gem is there to take once the party's doubles
have fallen).

**Through the game's own windows.** What a player does in a window of the HUD the bot does there too, in sight:
a body or a container is opened by the host standing by it and emptied with its window's Take All (what brings up
no window is nothing a player opens, and is left); the dead of earlier fights still lying about with something on
them are found and looted the same way, but only where nobody could see it (the myconids take the emptying of their
dead for theft). The Emerald Grove's idol is never taken or used. Weapons and armour change hands with no window
opened (the Tab view of everyone's equipment and packs is never opened by the bot, and closed where it is up). A level earned is taken by
the button on the member's portrait and the level-up screen's Accept (a fighter's manoeuvres ticked there). The screen's
opening show runs about twenty seconds whatever the game's speed or a key pressed (tried: Space, Return, Space held,
closing and opening the screen again, the clock at 8x), and takes no click of the mouse; what the controls' own methods do goes through it: the
feat tab is opened by a mouse click once the show is over (the tabs' own list selects it but builds none of its content, and anything
done meanwhile keeps the show from ending: a screen once stood stuck for nine minutes that way; the bridge takes whole numbers only for a place
on the screen), the feat is chosen in the feats' list (an "Ability Improvement": two points to the ability the
class lives by, clicked on the screen's own plus buttons), and the level taken as soon as Accept allows it, so a level is
usually done by the time the show would end; what asks the mouse (spells to pick, manoeuvres to tick) waits for the show's end, its panel gone
from the tree and its texts standing still. The game runs at its fastest while the screen is up; a screen that asks for more (spells to pick,
a feat) is closed, written down in the state folder (`screens/`) and its level left for later: never taken with
the story's own call, which takes a level with nothing chosen (a wizard reached level 4 so with the six spells it
began with). A jailed party's belongings are fetched from the prison's chest before
anything else. No window is answered, acted in or closed before it has been up for a moment (`play::SHOW_FOR`, 1.5 s:
a book, a reward, a notice, a container's window, the party's panel, a trader's), so that what it shows is seen as a
player sees it; the map and the level-up screen have their own waits.

**The Emerald Grove stays open** (a second run found it locked down for good, with the owlbear's cave and the hag's land
behind it): the druids' ritual goes ahead, and the Grove seals once the party leaves it after the goblin camp's fall, unless
Kagha has been denounced first (`DEN_State_RitualStopped`). So, right after Arabella is freed, the swamp's shadow tree is used
for her letter and the druids' leader talked to with the proof read (`find the shadow druids' letter in the swamp`, `denounce
Kagha before the druids`: optional, given up like any other when the way or the dialogue does not come off); the goblins' temple
comes later in the line. Untried on the game yet.

**Talks in camp.** A companion out of the party waits in camp, off the level's map (Halsin back from his portal with
Thaniel): a talk the walkthrough wants with one is had there. No walk leading to it, the party goes to camp, walks up to it
and talks to it, whether or not it shows something to say, before the camp is left (twice at most for one talk).

**Interacting with everything that does no harm.** The ground explored, the party walks up to each waypoint of the level it has
not stood by (a waypoint unlocks as a party member comes by, `explore::shrines`, kept across runs), and, while it explores or
hunts and in camp, to every other friendly, living character within 30 m that has something to say (the story's named people,
anybody the game has a dialog for, and every animal, the camp's pets in camp too) and speaks to them once (`talkers`: nothing is
left unspoken to that a player would click; a conversation that does not begin is left after five seconds; who was spoken to
before the last save is not walked up to again after a load). **Animals are spoken to in their own tongue**: an animal answers
only one who speaks with animals (the game tags that one `PETPAL`), so before a talk with one, whoever of the party knows a
speak-with-animals spell (a druid's, a ranger's, a bard's, a wild-heart barbarian's, a warlock's beast speech, a forest gnome's)
casts it on itself, which out of a fight is a ritual and costs no slot, else drinks a potion of animal speaking from its own
pack; where nobody can, whoever leads speaks to them as they are, and no spell is handed out (a barbarian takes the Wildheart's path at the third level for
that ritual: `levels::paths`); the one who has the tongue walks up and speaks (selected, as the game shows a conversation only to the one in it), and the
walkthrough's own talks with animals (the courier's dog, the squirrel, the bear in the elevator) are had so too where the host
can come by the tongue. Books are read, containers emptied and
locks picked as before. An activity by the way that holds the host within 3 m for eight seconds and eight steps with nothing got
is left for a minute, twice as long each time after (`story::sides`). Whatever is done in passing (a talk, a thing picked up, a chest, a trap) is walked to at once,
only where it is a few metres off or by the way, and never by a long way round or through a door that leads elsewhere;
what is passed by is not gone back for (but on the ship). The map's quest markers (the places the active quests point to) within a short walk (15 m) are gone to before the ground is
explored, so the short sidequests are done first (and whoever has a "!" within 90 m is spoken to); the rest are walked to one after another, nearest
first (`explore::quests`), clear of what the party is no match for and of the grounds it keeps out of; what is to be done there is
done by the talking, looting and picking up that go on wherever the party is. The levers, switches, buttons, cranks, wheels, valves, handles, pedestals, orbs, sigils, glyphs and idols that nobody owns are tried once each: those within 10 m of the party as it explores (clear of what it is no match for); traps, bombs, mimics, gates, elevators and panels are left alone, and what the walkthrough works (a platform's lever, an altar's sockets) is its own.

**Never four apart.** All four stay chained, the burning inn's objectives included. Only where the host must go on alone (a walk past watchers, a long jump down) the companions
are unlinked from it but stay chained to one another, the first leading and the rest following it: two groups at most (`travel::part`).
Four soloists is for a puzzle or an event that needs it, and none of the walkthrough's does.

**One company.** The six origin companions are never struck by the bot, whatever the game makes of them for a
moment, and no answer that sets them against each other is ever given ("Side with ..."). Where a failed roll leaves
only such answers, or the game has turned one of the company hostile, the last save is loaded and the moment
played again; the game is never saved in that state. The party stays together: the host waits for the others
before a door or a fast travel that would part them, and walks back for whoever does not come; where no walk leads
back to it (it stayed below when a platform left), the party travels by the map to a waypoint of the region, which
sets everybody down together.

**Puzzles.** The story line's puzzles are in the walkthrough from the game's own story scripts (`Goals/*.txt`: the temple's moon
disks, the Thorm mausoleum's three buttons in their order, the Gauntlet's rings, trials, disc and altars, the tombstone shop's
painting, button and word of passage "Sicarius", the death knight's "victim's hand", the amulet at the temple's doors, the colony's
lift ...), and a web research of 2026-12-14 (bg3.wiki, Fextralife and others, per act) found nothing on the main path that is
not there. What the research and the scripts add that the line does not do: the Sharran fort in the Underdark (`Act1_UND_SharFort.txt`)
shoots a beam from the eyes of two statues at whoever comes near; the beams stop for good when the gem `S_UND_Gem` (up inside the fort)
is destroyed, or by a lever `S_UND_SharFort_Lever_Trap` that is off the stage, or while it is under the Sussur tree's anti-magic, and an eye
hit goes blind for eleven seconds. The party took the beams, fled from them by the map ([`travel::harm`]) and came back to them again and
again; a place that harmed it out of a fight is now kept off every way of an exploring or hunting party, or of a side matter, for
three quarters of an hour (a wide disc of spots, `harmed`: a story objective that goes to one place is let pass it if there is no other
way), and what lies only beyond it is left for the time being. Other optional ones the research lists and the line does not do: the
Zhentarim hideout's password ("Little serpent, long shadow"), the Arcane Tower's generator (a Sussur bloom), the Dank Crypt's hidden buttons,
the Underground Passage's three rune statues, the Brain Mapping puzzle of the colony.

**Doors and ladders.** No walk is ever ordered through a closed door (the engine would set the walker down behind
it); a door on the way (a walk's or a jump's) is opened first, one a fire or a blow has jammed is struck down, and a
locked one ends the way. A gate whose name says neither door nor gate is listed with the levers that work it (the Dank
Crypt's metal gate): whoever comes up against it, host or follower, pulls the lever on its own side. A door the level's
grid leaves no ground under is listed (`chart::GATES`) and walked through once it is open or broken. Doors, hatches and holes that lead to a part of the level no ground joins to the rest (the
goblins' temple to its worg pens) are used as a player uses them. A ladder is used once a climb: used again while the
climber is on it the game takes it straight back, so a climb ordered is left to end (the bridge clears the climber's
queued orders as the climb begins, `bridge/climbs.rs`: the engine goes on with a story's use of a ladder for ever
otherwise), and a walker that has taken one ladder three times in a few minutes leaves what it was after. One seen at a ladder's
end and found at its foot again, unordered, was walked back down by the engine, which has no path on from that end: the ladder is
left out of the ways for half an hour (`travel::ladder::led_back`). A jump that
did not happen keeps its spots off the way for a minute, and no jump is planned from or to within six metres of it for
three minutes (half an hour where two did not land: a wall, a rail or a door the map took for a gap is not tried again spot by
spot along its length).

**The party follows by itself**, as a player's does: the engine walks the companions after the host and makes them
jump where the host jumped, for as long as they are linked to the host's group. An order of the bot's own to a
companion (a fight's) unlinks it, so out of a fight the bot links everyone near again, and leads back by the map's
way whoever was left far behind.
Whoever is in the middle of a jump gets no other order till the game tells the jump's end (`chart/climbing.rs::mid_jump`): a call back to the party half a second after it
set the jumper back on the ledge, three times over, and the party was split at the astral prism's exit (2026-12-23).

**Nothing is walked through**: told to walk where it has no way, the engine moves the walker to the far side at
once. So no walk, jump or use is ordered across a closed door's leaf (read from its place and turn; the doors are those of
the level's files and every door or gate the story's scripts name that stands on the level: the crèche's main gate is in
no level file), the way goes round or opens it as a player would (a door the story slid away, into the floor or a wall, counts as open though
nothing says so), and a stretch the engine is ever seen to move a walker across, to where it was ordered, is kept for
good and never ordered across again (`memory.json`: `walls`).

**Another character.** `run --new-game --race Drow --subrace "Seldarine Drow" --class Bard --background Charlatan
--name Nym` (also `--subclass`, for the classes that choose one at the first level) asks for that character: the creation
screen's tabs are gone through and each is picked by its label, and what is still pending is filled with the game's own
recommendation (`menus::creation`). Names are checked against the game's lists before anything starts. This has not
been run against a live creation screen yet, and the fighting is still written for the companions' and the default
character's abilities.

**Locks.** A locked door on the way, and a locked chest that is nobody's with something in it, is picked: the host,
when it holds the party's thieves' tools (`OBJ_Kit_ThievesTools`), rolls Sleight of Hand against the act's medium
difficulty (the game's own dice in their window on screen, asked of the story with `RequestActiveRoll` as its scripts ask
for a skill check; the die is clicked as in a conversation and the answer comes as `RollResult`; traps are disarmed the
same way), and the lock is opened (`Unlock`) on a success, tried again a moment later on a failure
(six tries). The game's own picking is a click that no story call makes: `Use` on a locked thing only tells the story it
was used locked (`GLO_UsedLockedItem`). Only where no crime could be: the game's `Lockpicking` crime is seen from 20 m
and heard from 6, so nothing that has an owner is picked while somebody alive who is not of the party (and no animal) sees it (`HasLineOfSight`,
within 26 m) or stands within 6 m; a door is picked whoever's it is, a chest only when it is nobody's (what is taken from
another is stolen) (`story::loot::lock`; such a container is left for three minutes, then asked about again).

Where a guide's places are known they are walked to first, and unseen ground much nearer than the next of them is
swept on the way; an area is left for the while when a place elsewhere is less than half the walk of what is left of
it. Somebody who walks off while being walked up to for a word is not followed round. then every remaining part of the walkable ground, so no corner is left. Enemies too strong (the
dens' creatures too, never hunted) are kept clear of until the party is stronger.

**Traps** (`loot/traps.rs`, `chart/measure.rs`, `map/route.rs`). Whatever harms the party out of a fight is told in the log, with what did it and where. Each
kind of trap is kept off by its own berth, from the game's data and bg3.wiki/wiki/Trap: a tripwire along its whole length, a plate by a metre, a mine by 1.2, a
glyph by the reach of its burst, a vent by its mouth; the ways go wide of it where there is room and close by where there is not, so
that no trap shuts a corridor a player walks through. Seen traps are disarmed (one roll; a failed one sets the trap off, as the game has it), and a disarmed
wire is taken off the stage, as it is when a player cuts it. One is gone up to where it lies in passing, bars the way, or holds one of the party back
behind it (`travel/group.rs::held_by_a_trap`), and is walked back to for nothing else. What the level's files do not call a trap and bites all the same (the orbs in the cellar of
Jaheira's house) is in a list of its own, and ground that burns, freezes or poisons is gone round, or left at once by whoever stands on it.

**Guarded ground** (`chart::measure::WATCHED`). Ground whose guards strike at whoever steps on it is off the ways until the story opens it: the
South Span checkpoint, the yard behind the circus's gate, the Counting House below its stairs. In the bank the line asks for a pass first, shows it at the stairs and before the vaults,
and where the bank is at war with the party already, beats the guards rested. Gates that fall between the host and the others are
opened by whoever stands nearest to what opens them (`travel::cut_off::by_nearest`).

**Inspiration** (bg3.wiki/wiki/Inspiration). A deed that suits somebody's background earns the party a point, four at the most, and a point rolls
failed dice again. The bot clicks the dice window's own button: for any failed check of a conversation, which is had but once, and for a lock or a trap
only out of a full purse, where the next point would be lost. Deeds a short way off are in the walkthrough (the gremlin in the Baldur's Mouth's press for Gale the Sage, Nina
Dortmell for the Acolytes), most others are on the story's way. The log tells each point earned and spent.

**Not going in circles.** A walk is ordered a hop at a time, and each way the map finds is followed cell by cell, so
three loops had to be caught that each lasted a minute or more before: the cell of the way right before a door's use or
a jump's take-off, a step off, is no walk the engine starts (it is stood on: the next leg is taken), the same walk
ordered six times from the same spot is one nobody carries out (the spot is kept off and the way found again), and a
walker about one spot for nine seconds of walking, whatever it does there (to and fro between two cells of a ramp it
stands above on a bit of scenery), has its walk dropped and the spots it was sent to kept off for three minutes
(`travel::Travel::hemmed`, `chart::Chart::keep_off`; a spot that stops the party on a second visit is kept off for
three quarters of an hour). Where such spots are all that ends the host's way, about it (`chart::diag::penned_in`) or
anywhere along it (`cut_off`), they are let go of and it is walked again, after twice as long each time. One who is led
after the host and ordered four times to a spot without coming any nearer has the ways go round that spot
(`travel::leaps::Closings`). An enemy to be attacked that is out of sight is walked into sight of first (bolts were shot at
a closed door), and a talk of the story's line that comes to nothing twelve times running is given up.
The explorer asks the map's way about the nearest tile
before walking to it (a tile the walk costs reach and the way does not, as the doors, locks and jumps stand now, was walked
towards for minutes: a third of an hour's exploring in the run before), leaves one at once where the way ends more than ten
metres short of it, and leaves for good a tile no walk got to twice (`memory.json`: `failed`, kept across runs and passes).
Where no walk leads on, the waypoints whose places are known were asked of the map first (a walk from one that leads on is
taken by the map), and only those not known yet are travelled to in turn, so that no part of a map is left unvisited and none
is travelled to twice for nothing; a tour that finds none left is not begun again for twenty minutes, and the log tells where
the ground no walk leads to lies (`no walk leads to the N tiles left ...: 11 about [x, y, z]; ...`). A level can make part of
itself unreachable for good: the Emerald Grove is sealed (gate locked, its lever destroyed) once too many tieflings are gone
as the party leaves after the goblin camp's fall, and the owlbear's cave and the hag's hut lie past it.

**No endless waiting**: the host waits for companions who trail behind it (past 12 m), but one that mills about without coming
nearer or walking off (the companions do so in camp, about their corners) is no more on its way than one that stands, the
camp is told by the minimap's "Campsite" where no event told of the way there (a save loaded in camp), and a host that
has waited four minutes for the party goes on for three minutes without waiting (only for a companion who cannot be got back). A tile no walk got to leaves its neighbours
within 50 m out of the pass as well. A companion's challenge in the night ("Let's fight. I will show you that I'm worthy
of your obsession.": the duel turns her hostile for its length, which "one company" answers by loading the save, to be
asked the same again) is declined: the answer that declines is the one taken.

**The camera stays with the host**: the game's follows whoever is selected, so out of a fight the host is selected
again whenever the game or a click of the bot's own has left a companion selected (`bridge/camera.rs`). In a fight the
game selects whose turn it is.

**How fast the bot thinks.** Each question to the game waits for the story's next tick (the bridge asks for one every
10 ms of game time, so a request costs 20-40 ms), whatever the number of questions in the request; so a step asks as
little as it can, in as few requests as it can (the party's spread is asked in one), and the loop pauses 5 ms between steps (30 while others take their turns or the screen is black). A fight runs at the
speed asked for while the others take their turns, and while the party's own blows and spells play out, where nobody
of it walks.

**The host** (`host/`): starts the game on the integrated GPU (the NVIDIA GPU stays asleep), with a frame-rate
counter in its top left corner (MangoHud's, where installed; `--no-fps-counter` leaves it out), only ever one copy,
with lowered graphics (FSR upscaling from a fraction of the resolution) and a frame-rate ladder that goes both ways,
judged by the average frame rate at 1x speed (every few minutes the game is slowed to normal speed for some seconds and
its frames counted; the last three such counts are averaged): a step lower below 30 fps, a step higher above 60, FSR's share of the resolution being the first dial
(at most 38 frames are drawn in a real second, `MOST_FRAMES`, and 30 while talks and scenes play at 1x, `CALM_FRAMES`, so that the graphics chip has time for the other windows: at 60 it was busy 99% of its time
and they flickered; while that limit holds the ladder is climbed by hand only, by the number in the state folder's `graphics_step`)
(the game is saved and started again at a quiet moment, since it reads its settings as it starts; a step the frame rate
fell under 30 on is not climbed back onto); restarts a crashed or hung game (a game whose own process is gone at once: the integrated GPU's
driver resets itself now and then and takes the game with it); plays only while the battery allows it (stops below 30%, plays again
from 90%); mutes the game while it is not on screen and plays it at full volume when it is; and, for as long as the
bot runs, keeps the laptop awake and its screen unlocked (no automatic sleep, dimming, screen-off or lock, and no
sleep from the Sleep button or a closed lid either).

What the bot learns that outlasts a run (chasms, enemies too strong) is kept in `~/.local/state/bg3bot/memory.json`,
beside its logs (`bot.log`, `bridge.log`, `game.log`).

## Steam achievements

Finishing one playthrough comes first; achievements the bot can earn without risking it are added as it goes (each is
earned whether or not the account has it already). What the account holds is read from Steam's own cache, without a network
call: `python3 -I ~/Library/Application\ Support/bg3bot/probes/achievements.py` (the cache is written now and then, so a
run's newest unlocks show a while late).

All 54 are had (2026-12-24, 21:07). What a run can no longer have is had on a *side branch*: `bg3bot branch NAME` saves the run, loads a
save kept from before, goes through the branch's few steps and takes the run up again where it was
(`src/play/story/walkthrough/branches/`).

| Status | Achievements |
|---|---|
| Had by a side branch | Rude Crude and Full of Attitude (`shovel`), Murder in Baldur's Gate (`assassin`), A Grym Fate and Forged in Blood and Fire (`forge`), Mind Blown (`emperor`), To Bloom in Darkest Night (`orchid`), Ceremorphosis (`ceremorphosis`), She Cannot Be Caged! (`sazza`: Sazza is let out of the grove, spoken for before the drow, the party grown to level 6 at the Adamantine Forge and in Rosymorn's brewery, and she is set free in Moonrise's hall) |
| Had in this run | Crash Landing (Ansur is left be on the ground at a quarter of his life and struck down while he flies, which only his death or a stun ends, prone and paralysed he cannot be: `combat/plans.rs::without_ansur`; fallen on the ground instead, his fight is fought anew from the save before it, four times at most: `rollback.rs::fell_on_the_ground`) |
| Had at the end of the Wyll run | Leave No One Behind (all fifteen of the achievement's tieflings are in the company guard, `story/company.rs`) |
| One run led by the Dark Urge, at any difficulty | Hot Date (Karlach's: only the campfire scene after act 1's party begins it), Embrace Your Urge, Sins of the Father: had on 2026-12-24 (below) |
| Had by one Honour run played with the cheat (below) | Critical Hit (Tactician, which Honour has with it) and Foehammer |

**The cheat.** `bg3bot run --new-game --origin durge --difficulty honour --cheat` plays a campaign for the two achievements the bot's fighting is too weak for
(`src/play/cheat/`). There is no mod file: a session with one in the game's mod list is marked as modded and is given no achievement, so the cheat goes through the bridge, by the
story's own calls and events, and the mod list stays the plain game's. The game is begun on the ship as any other, in the mode that counts; from there the bot leaps straight to the last
land, and in it to the last decision about the brain (`cheat/leap.rs`); that decision, the ending and the credits are played, and the game's own check at the credits gives the achievements.
Honour mode has a single save, so a copy of it is put by whenever the game has written it (`saves-aside/honour/<campaign>`), and where the bot would load an older save elsewhere the game is
stopped, a copy put back and the game started again (`cheat/honour.rs`). Whether a campaign is played with the cheat is kept in its own memory: the others are played as before.

Once Ansur is beaten nothing in the city brings an achievement any more, and the bot lets its side matters be
(`walkthrough/gone.rs::homeward`): the House of Hope, Gortash's stone, three minutes of shopping, then the brain. What is seen through all the same
is the steps of the quests still open in the game's journal (`explore/areas/journal.rs::steps_left`: Lorroakan's tower, the clown's last piece and
the way to his ringmaster), and every step that leads out of a place the party stands in. Zevlor's Hellriders are not called in the last battle:
he is one of the fifteen tieflings. Rested in camp before the boat, the party takes Karlach along in Gale's place (`roster/mod.rs::for_the_brain`).
In the Upper City the sewers are let be on the way home (`gone.rs::SEWERS`): they lead nowhere the ending needs. The strange ox is among the allies only if it was carried into the city: told
yes in Rivington, it lies there as an apple, which is picked up (`act3.rs`, `OX_APPLE`). The ramp down to the Netherbrain at the Morphic Pool is not on the map: it is walked over the engine's ground (`travel/flood.rs::LACKING`).
The last battle asks for full slots: a restoration station written off from afar is gone to again from near (`upkeep/stations.rs::NEARER`; the High Hall's pods work once each). In the brain's mind nobody is held back as
near death or for fear of a free blow, a caster out of a spell's reach of the brain flies nearer, and spells are aimed at its hit proxies, which take them where the brain itself does not (`combat/mind.rs`).

**The House of Hope** (`walkthrough/allies/hope.rs`) is broken into through Helsik's ritual, the party rested. Hope's likeness is promised
help and dresses the party as debtors; the archivist is frightened out of his invitation; Haarlep falls for the key of Raphael's safe; the
word in it uncovers the Orphic Hammer; the hammer breaks Hope's chains; and Raphael is fought at the gate, Hope and Yurgir beside the party.
Until the hammer is taken an alarm loads the save. The pool in the boudoir, bathed in twice, is the house's only rest.

**A run for the quests.** `bg3bot run --new-game --origin karlach --quests` plays a campaign for its quests (`walkthrough/city/questing.rs`): every quest of the journal is done and
every fight on the way fought, the nearest first in the wild country, and no land is walked over for the sake of having seen it. The sweep a land ends with is walked only by a party short of the level
the next land asks; areas not set foot in hold up no point of no return; nobody camps or finds a waypoint for its own sake. The prologue's ship is still walked to its last corner,
its chests, corpses and fights had and its furniture let be (`loot/touch.rs`). Whether a campaign is played so is kept in its own memory (`quests`).
With `--everywhere` beside it every part of every land is walked over as well: the sweep a land ends with goes to every patch of bare ground a walk leads to, the areas not set foot in are asked for
before each point of no return, and all of it comes after the land's quests, in one round (`everywhere` in the campaign's memory).
The first act's lands are walked over so in every such campaign's first pass. A party that went down to the second act with quests of the first left open is sent back for them by the mark `act2::ACT_ONE_FIRST` in
its memory's `given_up`: the steps of `undone::trip::OPEN_YET` are taken up again, no land is explored and nothing hunted, and it goes back to the Last Light Inn once they are done.

**The monk's amulet** lies over the lava west of the Adamantine Forge (`strikes/gap.rs`, `act1/side/forge.rs`). From the forge's platform each member jumps off the rim to the cave and walks on at once, as nobody can land
on a taken spot; two jumps from bank to bank follow, on spots written down from the game's own ground. The lava elemental comes to the party there, and the chest's lock is picked. These steps come back until the
amulet is had or given up, and the map takes the party out only then. What the forge cast is kept by name in the memory's `made`, so that a restarted bot still knows what to pick up.

**The Dark Urge's run.** `bg3bot run --new-game --origin durge` begins it (`--difficulty tactician` as well where that is wanted; the bot never changes it). What it does otherwise than any other lead is told by the game's own tag of the character
(`src/play/story/walkthrough/city/urge.rs`, `src/play/dialog/urge.rs`):

- Karlach walks with the party in Gale's place, is asked for the night of the tieflings' celebration, and nobody else's advances are taken up.
- Mended by Dammon a second time, she is waited for at the camp in the cursed lands for the night that makes the two partners, and in the Lower City
  for the night at the town (Hot Date), before Orin is gone to.
- The urge is held until then: Isobel and whoever the butler names live. Alfira does not, whatever is said: the story kills her in the host's sleep.
- Orin asks for a duel, which the others break as they join it: her temple fights too then, and the gift is not lost by it. The duel lost, or the
  father refused, a save is loaded. His gift is taken (Embrace Your Urge), for which Jaheira and
  Minsc turn on the host for good, and the brain is claimed in his name (Sins of the Father), which rolls the credits with no docks and no party after.

## Running

```sh
cargo build --release --workspace     # the bot and the bridge
target/release/bg3bot run --detach    # play in the background (a systemd user service): closing the terminal is fine
target/release/bg3bot run -v          # or play in this terminal (Ctrl-C stops the bot, the game keeps running)
target/release/bg3bot run --new-game  # start a new playthrough instead of continuing the latest save
target/release/bg3bot status          # the level, the party, the quests
target/release/bg3bot load 1          # have the bot load the save before the newest (autosaves counted)
target/release/bg3bot load --quicksave 445   # or a save by its number, wherever it stands in the Load list
target/release/bg3bot ui              # the game's UI tree
target/release/bg3bot osi query GetPosition S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604 _ _ _
target/release/bg3bot stop            # stop playing: the bot (its service, or one in a terminal) and the game
```

## Running in the background, 24/7

`bg3bot run --detach` hands the playing over to a systemd user service (`bg3bot.service`) and returns. The unit
(`systemd/bg3bot.service`, kept inside the program) is written to `~/.config/systemd/user/` with the bot's own path and
the options given (`--speed`, `--game-dir`, `-v` ...; `--new-game` is passed on once, not at every restart), so it
works from any folder and needs no install step. The service outlives the terminal, belongs to the graphical session
(it ends at logout), and systemd starts the bot again 15 seconds after it dies; it is left stopped once the playthrough
is complete.

```sh
target/release/bg3bot service status     # whether the bot and the game run
target/release/bg3bot service logs       # follow what the bot does (journalctl --user -u bg3bot; also bot.log)
target/release/bg3bot service restart    # after a rebuild: the new bot attaches to the running game
target/release/bg3bot service stop       # stop the bot; the game keeps running (bg3bot stop stops both)
target/release/bg3bot service start      # start it again, with the options of the last run --detach
target/release/bg3bot service enable     # also start it at every login (disable undoes it)
target/release/bg3bot service uninstall  # stop it and remove the unit
```

**While the bot runs, the laptop stays awake and its screen stays unlocked**, whether it runs as the service or in a
terminal. It holds logind's locks against sleep, idling and the lid switch (`systemd-inhibit`: with these, even the
Sleep button and a closed lid do not suspend the machine) and the desktop's own (`kde-inhibit`: no automatic sleep, no
dimming, no screen-off, no screen lock; `gnome-session-inhibit` on GNOME). The locks are released the moment the bot
ends, whichever way it ends (stopped, crashed or killed), and the desktop's usual power saving applies again. Locking
the screen by hand still works, and the bot plays on behind the lock screen.

On macOS the bot keeps the system's **Game Mode** off while it plays (`host/mac/game_mode.rs`, by Xcode's `gamepolicyctl`; `bg3bot stop` gives it back).
The system switches that mode with every change between the game and another window, and slows all other windows' programs with it; on macOS 27.3
that can meet a program just being started, both wait for each other in the kernel, and two minutes later the whole computer restarts
("userspace watchdog timeout: no successful checkins from WindowServer", 2026-12-23).

On macOS the launchd agent never runs the bot where it was built: a program that stands in the Documents folder makes the
system ask the user, at every start of a rebuilt one, whether it may read that folder, and the bot and the game wait on the
answer. So `run --detach`, `service start` and `service restart` keep a copy of the program and of the bridge library in
`bin/` of the state folder (made again where the bytes differ, put in place by a rename) and the agent's definition names
that copy: a rebuild and `service restart` need no answer from anybody. The game's own folder is in Documents
(`~/Documents/Larian Studios/Baldur's Gate 3`: the graphics settings the bot writes, the saves it copies aside), and the system asks,
for a program it does not know, whether it may read that folder: a program signed only by the linker is known by the hash of its
code, so each rebuild asked again. So the copy is signed (`host/mac/signing.rs`) with a certificate made for the bot alone, kept in
a keychain of its own in the state folder (`signing.keychain-db`, made on first use with the system's `openssl` and `security`; the
user's keychains are left alone): the program is then known by that certificate, whatever its code, and the question is answered
once, ever (the first run after the signing was added asks once more). Where signing fails the program runs as it is, and says so.

The game runs in a systemd scope of its own (`bg3bot-game-*.scope`), not in the service: stopping or restarting the
bot never takes the game with it, and a bot started again attaches to the game that is running.

Changes are verified against the live game this way, not only with `cargo test --release`.
