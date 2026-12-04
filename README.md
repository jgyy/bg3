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
  faster runs the game faster (`--speed`, 2x by default).

It answers the bot over HTTP on `127.0.0.1:15541` (`/osi`, `/osi/batch`, `/events`, `/ui/tree`, `/ui/act`, `/input`,
`/configure`).

**The bot** (`src/`) runs a loop of steps (`play/`): read the new story events into what it knows (`state`), read the
screen, and do one thing:

- the screens around the game (`menus`): splash, main menu (Continue, or New Game with `--new-game`), Explorer
  difficulty, the default character, pop-ups and questions (yes only to what the bot asked for: a journey, a rest),
  the game over (load the newest save, older ones after repeated falls);
- dialogs (`dialog`): skip lines, roll the dice, pick answers (the walkthrough's wishes, else a way out of a
  conversation it wants nothing from; never send a companion away);
- fights (`combat`): on each party member's turn a bonus action (healing word, rage, second wind), then the story's
  need, help a downed ally, or attack the nearest enemy (cantrips and guiding bolt from afar), then end the turn as
  soon as the game says the action is done;
- the story (`story/`): the walkthrough's objectives in order (`walkthrough`: use the Nautiloid's helm, recruit
  Shadowheart, Lae'zel and Gale, drive off the goblin raid, gain experience, take the road to the Mountain Pass ...),
  hunting enemies the party can beat for experience (`hunt`), levels and rests (`upkeep`: short rest, then long
  rest in camp, leave camp), and walking (`travel`).

**Walking is a player's walking.** The engine walks a character up to about 56 m; a farther order moves it there at
once, so no order goes farther than 40 m and a far target is reached in 30 m hops along spots the character can stand
on, around dead ends, clear of chasms. The bot never teleports anyone.

**The host** (`host/`): starts the game on the integrated GPU (the NVIDIA GPU stays asleep), only ever one copy,
with lowered graphics (FSR at 50% render resolution) and a frame-rate ladder (lower settings while the average is
below 30 fps); restarts a crashed or hung game; plays only while the battery allows it (stops below 40%, plays again
from 90%); mutes the game while it is not on screen and plays it at full volume when it is; keeps the machine awake.

What the bot learns that outlasts a run (chasms, enemies too strong) is kept in `~/.local/state/bg3bot/memory.json`,
beside its logs (`bot.log`, `bridge.log`, `game.log`).

## Running

```sh
cargo build --release --workspace     # the bot and the bridge
target/release/bg3bot run -v          # start the game and play (Ctrl-C stops the bot, the game keeps running)
target/release/bg3bot run --new-game  # start a new playthrough instead of continuing the latest save
target/release/bg3bot status          # the level, the party, the quests
target/release/bg3bot ui              # the game's UI tree
target/release/bg3bot osi query GetPosition S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604 _ _ _
target/release/bg3bot stop            # stop the game
```

## Running 24/7

`bg3bot service install` writes a systemd user service (`systemd/bg3bot.service`) that runs the bot (and through it
the game) and restarts it when it stops; `bg3bot service start|stop|status` controls it. Changes are verified against
the live game this way, not only with `cargo test --release`.
