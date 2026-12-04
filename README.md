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
  faster runs the game faster (`--speed`, 4x by default; the bot sets normal speed while a cutscene or a
  conversation plays, and the game's speed again a moment after). A fast clock runs ahead of the real one, so the waits the
  game makes *until* a time (`pthread_cond_timedwait`, `sem_timedwait` and their kin) are handed the real time at
  which the game's clock will show it; left as they were, each such wait lasted as long as the game had been running
  (a loading screen at 0% for minutes, a "verifying mods" step that never seemed to end).

It answers the bot over HTTP on `127.0.0.1:15541` (`/osi`, `/osi/batch`, `/events`, `/ui/tree`, `/ui/act`, `/input`,
`/configure`).

**The bot** (`src/`) runs a loop of steps (`play/`): read the new story events into what it knows (`state`), read the
screen, and do one thing:

- the screens around the game (`menus`): splash, main menu (Continue, or New Game with `--new-game`), Explorer
  difficulty, the default character, pop-ups and questions (yes only to what the bot asked for: a journey, a rest),
  the game over (the last quicksave by its key, older saves through the Load list after repeated falls);
- dialogs (`dialog`): skip lines, roll the dice, pick answers (the walkthrough's wishes, else a way out of a
  conversation it wants nothing from; never send a companion away). The game shows a conversation only to the one
  in it: when somebody speaks to a companion in passing, the bot selects that companion and answers (left
  unanswered, the companion cannot move and the party can leave for nowhere);
- fights (`combat/`): on each party member's turn what a player's turn holds and no more: one action (the story's
  need, a downed ally helped up, a spell that takes enemies out of the fight, else a strike at the enemy the party
  focuses on, or at the one the walkthrough names as the fight's leader), one bonus action (healing word, rage,
  spiritual weapon, second wind, a berserker's frenzied strike), the metres the game allows (a dash when they do not
  reach), then the turn is ended. The story's calls the bot acts through cost a character nothing in the engine's
  books, so the bot keeps a player's books itself (`combat/budget`): what each spell costs is read from the game's
  own data, and the spell slots, rages and once-a-rest abilities spent are kept in `memory.json` until the rest that
  brings them back;
- the story (`story/`): the walkthrough's objectives in order (`walkthrough`: use the Nautiloid's helm, recruit
  Shadowheart, Lae'zel and Gale, drive off the goblin raid, gain experience, take the road to the Mountain Pass ...),
  hunting the enemies the party outweighs for experience (`hunt`: hit points times levels, side against side), levels
  and rests (`upkeep`: short rest, then long rest in camp, leave camp; a long rest first when an objective leads
  into a hard fight and the party is worn), and walking (`travel`). Where the walkthrough names an outcome as
  beyond mending (a failed roll that turns a talk into a fight the party cannot win), the bot loads the last save
  and tries again, as a player does, and gives the objective up after ten tries.

**Walking is a player's walking.** The engine walks a character up to about 56 m; a farther order, or one to a spot
it has no path to, moves the character there at once, so no order goes farther than a 20 m hop along ground known to
be walkable. The bot never teleports anyone. The host walks on without a stop: the next hop is ordered as it nears
the end of the one under way, and the party is seen to (rests, loot, stragglers) every few seconds while it walks,
with everything that takes asked of the game in one request. Between regions it travels as a player does, by the
exits and, to a waypoint it has found, by the map.

**The map** (`src/map/`) is the game's own, read from its packages (`Data/*.pak`) as a player reads the map: each
level's walkability grid (`Ai/aigrid.data`: half-metre cells with their floor heights, several floors where decks lie
over one another) and its objects (`Items/_merged.lsf`: doors and ladders among them). The way to a target is an A*
search over the grid's cells; the host walks it hop by hop, opens a closed door on it, climbs a ladder where no walk
joins two floors, and jumps where a void no wider than a jump parts the ground (a broken bridge: the grid tells a void
from a wall). Where a level has no map the walking feels its way instead, by asking the engine which spots a
character can stand on (in hops around dead ends, clear of chasms).

**The party follows by itself**, as a player's does: the engine walks the companions after the host and makes them
jump where the host jumped, for as long as they are linked to the host's group. An order of the bot's own to a
companion (a fight's) unlinks it, so out of a fight the bot links everyone near again, and leads back by the map's
way whoever was left far behind.

**The host** (`host/`): starts the game on the integrated GPU (the NVIDIA GPU stays asleep), only ever one copy,
with lowered graphics (FSR at 50% render resolution) and a frame-rate ladder (lower settings while the average is
below 30 fps); restarts a crashed or hung game; plays only while the battery allows it (stops below 40%, plays again
from 90%); mutes the game while it is not on screen and plays it at full volume when it is; and, for as long as the
bot runs, keeps the laptop awake and its screen unlocked (no automatic sleep, dimming, screen-off or lock, and no
sleep from the Sleep button or a closed lid either).

What the bot learns that outlasts a run (chasms, enemies too strong) is kept in `~/.local/state/bg3bot/memory.json`,
beside its logs (`bot.log`, `bridge.log`, `game.log`).

## Running

```sh
cargo build --release --workspace     # the bot and the bridge
target/release/bg3bot run --detach    # play in the background (a systemd user service): closing the terminal is fine
target/release/bg3bot run -v          # or play in this terminal (Ctrl-C stops the bot, the game keeps running)
target/release/bg3bot run --new-game  # start a new playthrough instead of continuing the latest save
target/release/bg3bot status          # the level, the party, the quests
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

The game runs in a systemd scope of its own (`bg3bot-game-*.scope`), not in the service: stopping or restarting the
bot never takes the game with it, and a bot started again attaches to the game that is running.

Changes are verified against the live game this way, not only with `cargo test --release`.
