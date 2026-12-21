# Debug keys of the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states the debug chords of the vanilla client: the states in which a chord acts,
the key bindings of a chord key, and the release of the debug modifier after a chord. It states
the chords F3 + H, F3 + A, F3 + D, F3 + N and F3 + P, the option Advanced Tooltips that F3 + H
changes, and the debug messages that the chords add to the chat log. It also states the key
"Toggle GUI" (F1). The document does not prescribe an architecture.

## 0. Conventions

### 0.1 Terms

- **GUI unit**: as `client-chat.md`, section 0.1, defines it.
- **In a world**, **screen**: as `client-widget.md`, section 0.1, defines them.
- **Option**, **stored options**, **options file**: as `client-menu.md`, section 0.1, defines
  them.
- **Debug modifier**, **debug screen**, **pause screen with no menu**: as `client-menu.md`,
  section 0.1, defines them.
- **Chat log**, **chat screen**, **input box**, **message**, **tag**, **overlay message**: as
  `client-chat.md`, section 0.1, defines them.
- **Menu screen**: as `client-container-screen.md`, section 0.1, defines it.
- **Item tooltip**: as `client-container-screen.md`, section 0.1, defines it.
- **Key binding**: a function of the game that a key starts, with a language key as its name,
  for example `key.chat`. A key binding names a physical key position, not a character. The
  player can change its key in the "Key Binds" screen.
- **Press**: the first key-down event of a key. A **repeat** is a key-down event that the system
  sends again while the key stays down. A repeat is not a press.
- **Chord**: a press of the key of a debug key binding while the debug modifier is down. The
  **chord key** is the key of that debug key binding. "F3 + H" is the chord with the default keys
  of the debug modifier and of "Show Advanced Tooltips".
- **Chord that acts**: a chord that changes a state of the client, sends a packet or shows a
  message, as the rule of that chord states. A press of a key that is not a chord key, or a chord that its rule ignores
  in the current state, is not a chord that acts.
- **Screen takes a press**: the open screen gives the press a meaning in that screen. Then no
  chord gets the press (CDBG-KEY-002).
- **Advanced Tooltips**: the option of CDBG-TIP-001.
- **Debug message**: the message that a chord adds to the chat log (CDBG-MSG-001).
- **Client system message**: a message that the client makes itself. A message from the server
  is not a client system message.
- **Down**, **up**: the state of a key binding. A rule that reads a held key reads this state,
  for example the movement keys of `entity-physics.md`, PHY-INP-001. A press of a key in a world
  with no screen open puts its key bindings down. The release of the key puts them up.
  CDBG-KEY-001 states the debug modifier, and CDBG-KEY-004 states a chord key.
- **History**, **draft**, **chat delay**: as `client-chat.md` defines them: section 0.1, and
  CHAT-OPT-003 for the chat delay.
- **Local player**: as `client-camera.md`, section 0.1, defines it.
- **HUD**, **overlay of a resource reload**, **spectator**, **HUD game mode**: as
  `client-hotbar.md`, section 0.1, defines them.
- **Hidden HUD**: as `client-health-hud.md`, section 0.1, defines it.
- **Toggle GUI**: the key binding `key.toggleGui`, "Toggle GUI". Its default key is F1. It is not
  a debug key binding.
- **Level of the client**: the command level that the client last learned for the local player
  (`command-permissions.md`, PERM-LEVEL-003). Before the client learns a level, the level is
  `all`.
- **Previous game mode**: a game mode that the client keeps, or none. The `login` packet and the
  `respawn` packet set it to their field of the previous game mode (`dimension-change.md`). After
  that, the client can get a `game_event` with the event 3. When that event gives another mode
  than the HUD game mode, the previous game mode becomes the HUD game mode before the event.
- **Pause on Lost Focus**: the option of `client-menu.md`, MENU-PAUSE-013.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents". The language keys and their English texts are in
`assets/minecraft/lang/en_us.json` of the client jar.

The observer of each rule is a player in normal play who presses the keys, unless the rule names
another observer. Only CDBG-CHD-003 has an observer on the wire: the chord F3 + N sends
`change_game_mode`. The other chords and the key "Toggle GUI" send no packet.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CDBG-KEY` | a chord, the states in which it acts, the key bindings of a chord key, and the release of the debug modifier |
| `CDBG-TIP` | the option Advanced Tooltips and the chord F3 + H |
| `CDBG-CHD` | the chords F3 + A, F3 + D, F3 + N and F3 + P |
| `CDBG-HUD` | the key "Toggle GUI" |
| `CDBG-MSG` | the debug message and the chat log |
| `CDBG-DEV` | the intentional deviations |

### 0.4 Scope

In scope:

- the chord: the press order, the states in which it acts, and the screens that take its key;
- the key bindings of a chord key after a chord that acts;
- the release of the debug modifier after a chord, and after a press that is not a chord that
  acts;
- the option Advanced Tooltips: its default, its store in the options file, and the chord F3 + H;
- the chords F3 + A, F3 + D, F3 + N and F3 + P: their conditions, their results and their debug
  messages;
- the key "Toggle GUI": the states in which it changes the hidden HUD;
- the debug messages of these chords: their text, their style and the chat log.

Out of scope:

- the other debug chords and their messages. `client-menu.md`, MENU-PAUSE-007, states the chord
  of Escape. `client-game-mode-switcher.md` states the switcher of F3 + F4;
- the pause on a loss of the window focus, which F3 + P turns on and off. `client-menu.md`,
  MENU-PAUSE-014, states it;
- the parts of the HUD that the hidden HUD removes. The documents of the HUD state them, for
  example `client-health-hud.md`;
- the draw of a section between F3 + A and the end of its new mesh;
- the server side of `change_game_mode`, except the postconditions of CDBG-CHD-003;
- the debug screen, its content, and the key "Toggle Overlay" when its key is not the key of the
  debug modifier;
- the parts of an item tooltip that Advanced Tooltips adds (`client-container-screen.md`,
  CCS-TIP-008);
- the narration of a debug message;
- the "Key Binds" screen, except that it takes a press while a row waits for a key;
- the hold of F3 + C, which crashes the client.

### 0.5 Constants

| Value | Data | Rule |
|-------|------|------|
| Default key of the debug modifier | F3 | CDBG-KEY-001 |
| Default key of "Show Advanced Tooltips" | H | CDBG-TIP-002 |
| Default of Advanced Tooltips | off | CDBG-TIP-001 |
| Key of Advanced Tooltips in the vanilla options file | `advancedItemTooltips` | CDBG-TIP-001 |
| Default key of "Reload Chunks" | A | CDBG-CHD-001 |
| Default key of "Clear Chat" | D | CDBG-CHD-002 |
| Default key of "Cycle Spectator" | N | CDBG-CHD-003 |
| Level that F3 + N needs | `gamemasters` | CDBG-CHD-003 |
| Game mode that F3 + N asks for when the local player is a spectator with no previous game mode | creative (id 1) | CDBG-CHD-003 |
| `change_game_mode`: state, direction, id | PLAY, serverbound, 5 | CDBG-CHD-003 |
| Default key of "Toggle Lost Focus Pause" | P | CDBG-CHD-004 |
| Default of Pause on Lost Focus, and its key in the vanilla options file | on, `pauseOnLostFocus` | `client-menu.md`, MENU-PAUSE-013 |
| Default key of "Toggle GUI" | F1 | CDBG-HUD-001 |
| Colour of the prefix of a debug message | `FFFFFF55` (yellow), bold | CDBG-MSG-001 |

---

## 1. The chord

### CDBG-KEY-001: A chord

- **Inputs:** the key events of the keyboard, and the key of the debug modifier.
- **Behavior:**
  1. The debug modifier is down from its press to its release. This is the same in a world and
     outside a world, with a screen open or with no screen.
  2. A press of the debug modifier that the open screen takes does not put the debug modifier
     down (CDBG-KEY-002, step 1).
  3. A press of a chord key while the debug modifier is down is a chord. The debug modifier must
     be down before the press of the chord key. A press of H and then of F3 is no chord.
  4. The chord key matches by its physical key position. Shift, Ctrl and Alt do not change the
     match. Thus Shift + F3 + H is also the chord F3 + H.
  5. Only a press is a chord. A repeat of the chord key is no chord (CDBG-DEV-001).
- **Postconditions:** the player can press the chord key more than one time while the debug
  modifier stays down. Each press is one chord.
- **Edge cases:** when the debug modifier has no key, it is never down, and no chord occurs.
  When a debug key binding has no key, it has no chord.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: in a world, hold
F3 and press H three times, then release F3. The chat log shows three debug messages: shown,
hidden, shown. Then press H, and then F3. No debug message shows.

### CDBG-KEY-002: The states in which a chord acts

- **Inputs:** a chord, and the screen that is open or none.
- **Behavior:**
  1. When a screen is open, the screen gets the press of the chord key first. When the screen
     takes the press, no chord gets it, and the chord does not act.
  2. When no screen is open, or the screen does not take the press, the rule of the chord
     applies. The rule of the chord states its conditions, for example a world.
  3. A screen takes a press when the key has a meaning in that screen. Examples:
     - the key of `key.inventory` "Open/Close Inventory" in a menu screen closes the screen;
     - each key in the "Key Binds" screen, while a row waits for a key, becomes the key of that
       row.
  4. A text field takes the characters that a key types, not the press of the key. Thus a
     focused text field does not take the press of a letter. The text field gets the character,
     and the chord also gets the press.
  5. In a world with no screen open, a chord that acts gives the press to no other key binding.
     A press that is not a chord that acts goes to the key bindings of its key, as a press with
     the debug modifier up does. CDBG-KEY-004 states the key bindings of the chord key until its
     release.
- **Postconditions:** with the default keys, this table states F3 + H:

| State | F3 + H |
|-------|--------|
| In a world, no screen open | acts |
| A menu screen: the inventory, a container screen, the creative screen on each tab | acts |
| The creative screen on the search tab, with the search box focused | acts. The search box also gets `h` |
| The chat screen | acts. The input box also gets `h` |
| The pause screen, and the pause screen with no menu | acts |
| The game mode switcher | acts |
| The options screen and the option sub-screens | acts |
| The title screen, and each screen outside a world | acts |
| The "Key Binds" screen, while a row waits for a key | ignored. The row gets H as its key |

- **Edge cases:**
  - When the player gives the chord key a key that a screen takes, the chord does not act in
    that screen. Example: "Show Advanced Tooltips" on the key E does not act in a menu screen,
    because E closes the menu screen.
  - In a local world, the pause does not stop a chord. The chord acts on the pause screen.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: do F3 + H in each
state of the table. In each state with "acts", the option changes and a debug message goes to
the chat log. In the chat screen, the input box shows `h` after the chord. In the "Key Binds"
screen, hold F3, click the row "Show Advanced Tooltips" and press H. The row shows H, and no
debug message shows.

### CDBG-KEY-003: The release of the debug modifier after a chord

- **Inputs:** the release of the debug modifier, when the key binding `key.debug.overlay`
  "Toggle Overlay" has the same key as the debug modifier. This is the default: both are F3.
- **Behavior:**
  1. When a chord acted while the debug modifier was down, the release does not show or hide
     the debug screen.
  2. Else the release shows the debug screen when it is hidden, and hides it when it shows.
  3. These presses are not a chord that acts, so they do not stop step 2:
     - a press of a key that is the key of no debug key binding, for example F3 + W;
     - a press that the open screen takes (CDBG-KEY-002, step 1), for example F3 + E in a menu
       screen. The screen closes, and the release then shows or hides the debug screen;
     - a chord that its rule ignores in the current state.
  4. Each press of Escape with the debug modifier down that `client-menu.md`, MENU-DEV-015,
     names counts as a chord that acted.
  5. Step 1 applies to the next release of the debug modifier only. The press after that
     release starts with no chord.
- **Postconditions:**
  - F3 + H never shows or hides the debug screen. The release of F3 after F3 + H leaves the
    debug screen as it was.
  - F3 alone, a press and then a release, shows or hides the debug screen.
  - F3 + W, then the release of F3, shows or hides the debug screen. In a world with no screen,
    W also moves the player (CDBG-KEY-002, step 5).
  - F3 + A, F3 + D, F3 + N and F3 + P act in each state in which a screen does not take their
    press (section 3). Thus the release of F3 after them never shows or hides the debug screen.
  - F3 + F1 is not a chord. The release of F3 after it shows or hides the debug screen
    (CDBG-HUD-001).
- **Edge cases:** when "Toggle Overlay" and the debug modifier have different keys, this rule
  does not apply. The release of the debug modifier then never shows or hides the debug screen.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: in a world with
the debug screen hidden, do F3 + H and release F3. The debug screen stays hidden. Do F3 + W and
release F3. The debug screen shows. Open the inventory, do F3 + E and release F3. The inventory
closes, and the debug screen hides.

### CDBG-KEY-004: The key bindings of a chord key until its release

- **Inputs:** a chord that acts in a world with no screen open, and the key events of its chord
  key after the chord.
- **Behavior:**
  1. The press of the chord key goes to no key binding (CDBG-KEY-002, step 5). Each key binding
     of the chord key is up after the chord.
  2. Each key binding of the chord key stays up until the release of the chord key. These events
     do not put it down:
     - the release of the debug modifier;
     - a repeat of the chord key (CDBG-KEY-001, step 5).
  3. After the release of the chord key, the next press of that key is a new press. It is a chord
     when the debug modifier is down. Else it goes to the key bindings of its key.
  4. This rule applies to each chord that acts, and only to a chord that acts. A press with the
     debug modifier down that is not a chord that acts goes to the key bindings of its key. That
     key binding is down until the release of the key.
- **Postconditions:** with the default keys:
  - F3 + A and F3 + D do not move the player. This is also true when the player releases F3 and
    holds A or D.
  - F3 + W moves the player forward while W stays down (step 4).
  - The press of a movement key before the debug modifier is not a chord. Its key binding stays
    down while the player holds the key.
- **Edge cases:** a chord that acts while a screen is open gives no press to a key binding.
  This rule does not apply to it. The rule follows the keys that the player gives to the key
  bindings. Example: with "Clear Chat" on the key W, F3 + W clears the chat log and does not
  move the player forward.

Provenance: `source_suggested`; `design` for step 2 (CDBG-DEV-002). Kind: semantic; deviation for
step 2. Confidence: medium. Experiment: in a world, hold F3, press and release A, then release F3.
The player does not move, and the chat log shows the debug message of F3 + A. Hold F3, hold W
for 1 s, release W and F3. The player moves forward, and the debug screen shows or hides.

---

## 2. Advanced Tooltips

### CDBG-TIP-001: The option Advanced Tooltips

- **Observer:** the player who sees an item tooltip, and the options file as the client reads it
  at the next start.
- **Behavior:**
  1. Advanced Tooltips is an option with the values on and off. The default is off.
  2. Advanced Tooltips is one of the stored options. The client keeps it between two starts in
     the options file.
  3. No widget of the options screen or of an option sub-screen shows or changes Advanced
     Tooltips. Only the chord F3 + H changes it (CDBG-TIP-002).
  4. The vanilla options file stores it on the line `advancedItemTooltips:true` or
     `advancedItemTooltips:false`. When the line is not in the file, the value is off.
  5. Advanced Tooltips is not in `client_information`. A change of it sends no packet.
- **Postconditions:** these rules read Advanced Tooltips:
  - `client-container-screen.md`, CCS-TIP-002, CCS-TIP-007 and CCS-TIP-008: the parts of an item
    tooltip;
  - `client-creative-inventory.md`, CCI-SRH-002: the match of the search text;
  - `client-tooltip.md`, TIP-HOVER-001: the hover event `show_entity`.
- **Edge cases:** `client-menu.md` keeps the form of the options file out of scope. Step 4 states
  the vanilla file only.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: start a vanilla
client with a new game directory, open the options screen and close it. The options file holds
the line `advancedItemTooltips:false`. Join a world and do F3 + H. The line becomes
`advancedItemTooltips:true` before the player closes a screen or leaves the world.

### CDBG-TIP-002: The chord F3 + H

- **Inputs:** a chord of the key binding `key.debug.showAdvancedTooltips` "Show Advanced
  Tooltips". Its default key is the key at the position of H.
- **Behavior:** the chord acts in each state in which a screen does not take its press
  (CDBG-KEY-002). When it acts:
  1. Advanced Tooltips changes from off to on, or from on to off.
  2. The client writes the options file (`client-menu.md`, MENU-SAVE-001, step 4). MENU-DEV-011
     of that document states the moment of the write in mcrs.
  3. The client adds a debug message (CDBG-MSG-001). Its text is `debug.advanced_tooltips.on`
     when the new value is on, and `debug.advanced_tooltips.off` when the new value is off.
  4. The chord counts as a chord that acted (CDBG-KEY-003).
- **Postconditions:**
  - The chord has no other condition. It acts outside a world, in each game mode, with no
    permission, and with the option "Reduced Debug Info" on.
  - Each item tooltip that the client draws after the chord uses the new value. An item tooltip
    that shows at the time of the chord changes in the next frame. The mouse does not need to
    move.
  - The value stays after a disconnect and after a stop of the client.

| Key | `en_us` text |
|-----|--------------|
| `key.debug.showAdvancedTooltips` | `Show Advanced Tooltips` |
| `debug.advanced_tooltips.on` | `Advanced tooltips: shown` |
| `debug.advanced_tooltips.off` | `Advanced tooltips: hidden` |

Provenance: `source_suggested_black_box_confirmed` for the language keys and texts (the
`en_us.json` of the client jar). `source_suggested` for the rest. Kind: semantic. Confidence:
medium. Experiment: in a new game directory, join a world, open the inventory and point at a
stack of `minecraft:stone`. Do F3 + H. The tooltip adds the line `minecraft:stone` at once.
Stop the client, start it again and point at the stack. The line still shows.

---

## 3. The chords F3 + A, F3 + D, F3 + N and F3 + P

### CDBG-CHD-001: The chord F3 + A

- **Observer:** the player who sees the world.
- **Inputs:** a chord of the key binding `key.debug.reloadChunk` "Reload Chunks". Its default key
  is the key at the position of A.
- **Behavior:** the chord acts in each state in which a screen does not take its press
  (CDBG-KEY-002). When it acts:
  1. In a world, the client discards the mesh of each section and builds the mesh of each loaded
     section again. The new meshes use the blocks, the light and the biome colours that the
     client holds at the time of the build. The client computes each biome tint again, for
     example the colour of grass, foliage and water.
  2. Outside a world, the chord changes no state of the world. Only step 3 applies.
  3. The client adds a debug message (CDBG-MSG-001) with the text `debug.reload_chunks.message`.
  4. The chord counts as a chord that acted (CDBG-KEY-003).
- **Postconditions:**
  - The chord sends no packet. The client keeps each column, entity and block entity that it
    holds. The server sends no column again.
  - When the rebuild ends, the world draws as a new join with the same data draws it.
  - The chord has no other condition. It acts in each game mode, with no permission, and with the
    option "Reduced Debug Info" on.
- **Edge cases:** which sections draw between the chord and the end of their new mesh is
  unspecified. The order of the rebuild is also unspecified. A parity test must not compare the
  frames of that time.

| Key | `en_us` text |
|-----|--------------|
| `key.debug.reloadChunk` | `Reload Chunks` |
| `debug.reload_chunks.message` | `Reloading all chunks` |

Provenance: `source_suggested_black_box_confirmed` for the language keys and texts (the
`en_us.json` of the client jar). `source_suggested` for the rest. Kind: semantic; unspecified for
the edge case. Confidence: medium. Experiment: in a world, do F3 + A. The chat log shows
`[Debug]: Reloading all chunks`, and the sections of the world draw again. A packet capture shows
no serverbound packet of the chord and no new `level_chunk_with_light`.

### CDBG-CHD-002: The chord F3 + D

- **Observer:** the player who sees the chat log.
- **Inputs:** a chord of the key binding `key.debug.clearChat` "Clear Chat". Its default key is
  the key at the position of D.
- **Behavior:** the chord acts in each state in which a screen does not take its press
  (CDBG-KEY-002). When it acts:
  1. The client removes each message and each line from the chat log (`client-chat.md`,
     CHAT-LOG-001).
  2. Each message that waits in the queue of the chat delay (CHAT-OPT-003) leaves the queue. It
     does not show. The line `chat.queue` goes. The client forgets the time of the last shown
     message. Thus the next message that goes into the queue shows at the next tick.
  3. The scroll of the chat log becomes 0, and the flag "new since scroll" becomes false
     (CDBG-DEV-003).
  4. The chord adds no debug message.
  5. The chord counts as a chord that acted (CDBG-KEY-003).
- **Postconditions:**
  - These states do not change: the history with its chat text and its commands
    (CHAT-HIST-001), the file `command_history.txt`, the draft (CHAT-OPEN-002), the input of an
    open chat screen, and the overlay message.
  - Thus Up in the chat screen recalls the same inputs after the chord as before it.
  - The clear occurs at one moment. Each message that the client adds before that moment goes.
    Each message that the client adds after that moment stays and shows as usual.
  - In the open chat screen, the chord clears the chat log, and the input box also gets `d`
    (CDBG-KEY-002, step 4).
  - The chord sends no packet. It has no other condition.
- **Edge cases:** the order of the chord and of a packet that the client handles in the same
  frame is unspecified. A parity test must not compare a message that the client receives in
  the frame of the chord. The order of F3 + D and another chord in the same frame is also
  unspecified (CDBG-DEV-005). Outside a world, the chord acts, and the player sees no change.

| Key | `en_us` text |
|-----|--------------|
| `key.debug.clearChat` | `Clear Chat` |

Provenance: `source_suggested_black_box_confirmed` for the language key and its text (the
`en_us.json` of the client jar). `source_suggested` for the rest. Kind: semantic; deviation for
step 3 and for two chords in one frame; unspecified for the edge case. Confidence: medium.
Experiment: in a world, send `hi` and
`/help`. Do F3 + D. The chat log is empty and shows no debug message. Open the chat and press Up
two times. The input is `/help` and then `hi`.

### CDBG-CHD-003: The chord F3 + N

- **Observer:** the player, and the server on the wire.
- **Inputs:** a chord of the key binding `key.debug.spectate` "Cycle Spectator". Its default key
  is the key at the position of N. The local player or none, the level of the client, whether
  the local player is a spectator, and the previous game mode.
- **Behavior:** the chord acts in each state in which a screen does not take its press
  (CDBG-KEY-002). When it acts:
  1. When no local player exists, or the level of the client is below `gamemasters`, the client
     adds a debug message (CDBG-MSG-001) with the text `debug.creative_spectator.error`. It sends
     no packet.
  2. Else, when the local player is not a spectator, the client sends `change_game_mode` with the
     game mode spectator.
  3. Else, the client sends `change_game_mode` with the previous game mode. When the client has
     no previous game mode, it sends the game mode creative.
  4. In each case of steps 1 to 3, the chord counts as a chord that acted (CDBG-KEY-003).
- **Packet** (kind: wire): `change_game_mode`, PLAY, serverbound, id 5
  (`assets/mcrs/reports/packets.json`). It has one field: the id of the game mode as a VarInt.
  The ids are 0 survival, 1 creative, 2 adventure and 3 spectator.
- **Postconditions:**
  - A local player with no game mode in its own entry of `player_info_update` is not a
    spectator. Step 2 then applies.
  - The client does not change its game mode itself. The game mode changes when the server sends
    the change (`command-gamemode.md`, CMD-GM-003).
  - A request that the client sends adds no debug message. The server applies it as
    `/gamemode <mode>` that the player runs on itself: the change of CMD-GM-003 and the feedback
    of CMD-GM-004. The server ignores the request of a player below the level `gamemasters`, and
    sends nothing back.
  - The chord has no other condition. It acts in each state of the table of CDBG-KEY-002 with
    "acts", and with the option "Reduced Debug Info" on.
  - Outside a world, no local player exists. The chord adds the debug message of step 1.
- **Edge cases:** the chord does not wait for the answer of the server. A second chord before the
  change arrives uses the old game mode, and sends the same request again.

| Key | `en_us` text |
|-----|--------------|
| `key.debug.spectate` | `Cycle Spectator` |
| `debug.creative_spectator.error` | `Unable to switch game mode; no permission` |

Provenance: `source_suggested_black_box_confirmed` for the language keys and texts (the
`en_us.json` of the client jar) and the packet id. `source_suggested` for the rest. Kind:
semantic; wire for the packet. Confidence: medium. Experiment: as an operator in survival mode,
do F3 + N. The client sends `change_game_mode` with 3, and the player becomes a spectator. Do
F3 + N again. The client sends `change_game_mode` with 0. Deop the player and do F3 + N. The chat
log shows `[Debug]: Unable to switch game mode; no permission`, and the client sends no packet.

### CDBG-CHD-004: The chord F3 + P

- **Observer:** the player, and the options file as the client reads it at the next start.
- **Inputs:** a chord of the key binding `key.debug.focusPause` "Toggle Lost Focus Pause". Its
  default key is the key at the position of P.
- **Behavior:** the chord acts in each state in which a screen does not take its press
  (CDBG-KEY-002). When it acts:
  1. Pause on Lost Focus changes from off to on, or from on to off.
  2. The client writes the options file (`client-menu.md`, MENU-SAVE-001, step 5). MENU-DEV-011
     of that document states the moment of the write in mcrs.
  3. The client adds a debug message (CDBG-MSG-001). Its text is `debug.pause_focus.on` when the
     new value is on, and `debug.pause_focus.off` when the new value is off.
  4. The chord counts as a chord that acted (CDBG-KEY-003).
- **Postconditions:**
  - The chord has no other condition. It acts outside a world, in each game mode, with no
    permission, and with the option "Reduced Debug Info" on.
  - The next frame uses the new value (`client-menu.md`, MENU-PAUSE-014).
  - The value stays after a disconnect and after a stop of the client.
  - The chord sends no packet.

| Key | `en_us` text |
|-----|--------------|
| `key.debug.focusPause` | `Toggle Lost Focus Pause` |
| `debug.pause_focus.on` | `Pause on lost focus: enabled` |
| `debug.pause_focus.off` | `Pause on lost focus: disabled` |

Provenance: `source_suggested_black_box_confirmed` for the language keys and texts (the
`en_us.json` of the client jar). `source_suggested` for the rest. Kind: semantic. Confidence:
medium. Experiment: in a new game directory, join a world and do F3 + P. The chat log shows
`[Debug]: Pause on lost focus: disabled`, and the options file holds the line
`pauseOnLostFocus:false`. Click into another window and wait 2 s. No pause screen opens.

---

## 4. The key "Toggle GUI"

### CDBG-HUD-001: The key "Toggle GUI"

- **Observer:** the player who sees the HUD.
- **Inputs:** a press of the key of Toggle GUI, the current screen, and the overlay of a resource
  reload.
- **Behavior:**
  1. The press acts only in a world with no screen open, while no overlay of a resource reload
     shows.
  2. When the press acts, the hidden HUD changes from off to on, or from on to off.
  3. A press while a screen is open does nothing. It does not act later, when the screen closes.
  4. The debug modifier does not change the press. With the default keys, F3 + F1 is not a
     chord, and it changes the hidden HUD (CDBG-KEY-002, step 5; CDBG-KEY-003, postconditions).
  5. Only a press acts. A repeat of the key does not act (CDBG-DEV-004).
- **Postconditions:**
  - The pause screen, the chat screen, the death screen and each other screen stop the key,
    because each of them is a screen.
  - The hidden HUD is not an option. The client does not write it to the options file. It is off
    at each start of the client.
  - A leave of a world and a join of the next world do not change the hidden HUD.
  - The key adds no debug message and sends no packet.
- **Edge cases:** whether a press while the overlay of a resource reload shows, with no screen
  open, acts after the overlay ends is unspecified. A parity test must not compare it.

| Key | `en_us` text |
|-----|--------------|
| `key.toggleGui` | `Toggle GUI` |

Provenance: `source_suggested_black_box_confirmed` for the language key and its text (the
`en_us.json` of the client jar). `source_suggested` for the rest. Kind: semantic; deviation for
step 5; unspecified for the edge case. Confidence: medium. Experiment: in a world, press F1. The
HUD hides. Open the inventory and press F1. Nothing changes. Close the inventory. The HUD stays
hidden. Leave the world and join it again. The HUD is still hidden.

---

## 5. The debug message

### CDBG-MSG-001: The text of a debug message

- **Inputs:** the feedback text of the chord, a text component.
- **Behavior:** the debug message is a text component with no style of its own and three parts,
  in this order:
  1. the translation `debug.prefix`, in the colour `FFFFFF55` (yellow) and bold;
  2. one U+0020 with no style;
  3. the feedback text, with no style of its own.
- **Postconditions:**
  - The space and the feedback text are not bold. They have the default colour of the chat log.
  - The prefix and the feedback text use the current language.
  - In `en_us`, F3 + H gives `[Debug]: Advanced tooltips: shown` or
    `[Debug]: Advanced tooltips: hidden`.
  - In `en_us`, F3 + A gives `[Debug]: Reloading all chunks`. F3 + N without the level gives
    `[Debug]: Unable to switch game mode; no permission`. F3 + P gives
    `[Debug]: Pause on lost focus: enabled` or `[Debug]: Pause on lost focus: disabled`.
  - Each debug message of this document has the yellow prefix, the error of F3 + N included.
  - F3 + D and the key "Toggle GUI" add no debug message.

| Key | `en_us` text |
|-----|--------------|
| `debug.prefix` | `[Debug]:` |

Provenance: `source_suggested_black_box_confirmed` for the language keys and texts (the
`en_us.json` of the client jar). `source_suggested` for the style. Kind: layout for the colour
and the bold style; semantic for the text. Confidence: medium. Experiment: do F3 + H and take a
screenshot of the chat log at the GUI scale 2. The text `[Debug]:` is yellow and bold, and the
rest of the line is white and not bold.

### CDBG-MSG-002: The debug message in the chat log

- **Observer:** the player who sees the chat log.
- **Inputs:** a debug message, the option "Chat" (`client-chat.md`, CHAT-OPT-002), and the
  restrictions of the account.
- **Behavior:**
  1. The client adds the debug message to the chat log as a client system message, at once. It
     does not wait for the server and sends no packet.
  2. The message has the tag "system, single player" (`client-chat.md`, CHAT-LOG-005).
  3. The debug message is not the overlay message. The overlay message does not change.
  4. A client system message passes the visibility filter with each value of "Chat": "Shown",
     "Commands Only" and "Hidden". A restriction of the launcher or of the account does not
     remove it.
  5. The rules of the chat log apply to it as to each other message: the wrap, the fade, the
     scroll and the limit of 100 messages (`client-chat.md`, CHAT-LOG-001 to CHAT-LOG-004).
- **Postconditions:**
  - With "Chat" on "Hidden", F3 + H still shows its debug message in the chat log.
  - A later change of "Chat" filters the kept messages again (CHAT-OPT-002). A debug message
    stays.
  - In the open chat screen, the debug message shows at once at the bottom of the chat log.
- **Edge cases:** outside a world, the client draws no chat log, so the player does not see the
  debug message. Whether the chat log of the next world holds a debug message from before the
  join is unspecified. A parity test must not compare it. In a world, a disconnect removes each
  debug message with the other messages (CHAT-LOG-001).

Provenance: `source_suggested`. Kind: semantic; unspecified for the edge case. Confidence:
medium. Experiment: set "Chat" to "Hidden", join a world and do F3 + H. The chat log shows
`[Debug]: Advanced tooltips: shown`. Open the chat and put the mouse on the left edge of the
line. The tooltip `Server message.` shows.

---

## 6. Known vanilla quirks

None.

---

## 7. Intentional deviations

### CDBG-DEV-001: A repeat of the chord key is no chord

- **Rule:** CDBG-KEY-001, step 5.
- **Reference:** each repeat of the chord key is a chord, while the debug modifier stays down.
  When the player holds F3 + H longer than the repeat delay of the system, Advanced Tooltips
  changes at each repeat. The chat log then gets one debug message for each repeat.
- **Reason:** a player who holds the chord expects one change. With repeats, the final value
  depends on the time of the hold and on the repeat rate of the system.
- **Visible to the client:** yes, only when the player holds the chord key past the repeat delay.
  mcrs changes the value one time. The reference changes it at each repeat.
- **Bug reference:** none.
- **Test:** a differential test sends no repeat of a chord key, or it does not compare the value
  of Advanced Tooltips after a repeat.

The same reference behaviour applies to the chords of section 3. A hold of F3 + A builds the
meshes again at each repeat. A hold of F3 + N sends `change_game_mode` at each repeat. A hold of
F3 + P changes Pause on Lost Focus at each repeat. mcrs acts one time for each press.

### CDBG-DEV-002: The key bindings of a chord key stay up until its release

- **Rule:** CDBG-KEY-004, step 2.
- **Reference:** the key bindings of the chord key stay up until the next key-down event of that
  key that is not a chord that acts. These events can put them down while the player holds the
  chord key:
  - a repeat of the chord key after the release of the debug modifier. Thus a player who
    releases F3 and holds A starts to move left at a repeat of A;
  - the moment when the game takes the mouse pointer again, for example after the close of a
    screen. The client then reads each held key again.
- **Reason:** in the reference, the result depends on the repeat delay and the repeat rate of the
  system. A player who holds the chord key for the chord does not ask for a move.
- **Visible to the client:** yes, in two cases:
  - The player releases the debug modifier before the chord key and holds the chord key past
    the repeat delay. The player then moves in the reference.
  - After a chord in a world with no screen open, the player holds the chord key, opens a
    screen, and closes it. The player then moves in the reference.
  In mcrs, the player moves only after a new press of the key in both cases.
- **Bug reference:** none.
- **Test:** a differential test releases the chord key before the debug modifier, or it does not
  compare the movement while the chord key stays down.

### CDBG-DEV-003: The clear of the chat log resets the scroll

- **Rule:** CDBG-CHD-002, step 3.
- **Reference:** the clear keeps the scroll of the chat log. When the player did F3 + D in the
  open chat screen with the scroll above 0, each new line adds 1 to the scroll (`client-chat.md`,
  CHAT-LOG-001, step 6). No new message then shows until the player scrolls.
- **Reason:** an empty chat log has nothing to scroll. A message after the clear must show.
- **Visible to the client:** yes, only when the player scrolls the open chat up and then does
  F3 + D. mcrs shows the new messages at once.
- **Bug reference:** none.
- **Test:** a differential test does not compare the scroll or the visible lines after F3 + D in
  the open chat screen with a scroll above 0.

### CDBG-DEV-004: A repeat of "Toggle GUI" does not act

- **Rule:** CDBG-HUD-001, step 5.
- **Reference:** each repeat of the key of Toggle GUI changes the hidden HUD. When the player
  holds F1 past the repeat delay, the HUD hides and shows at the repeat rate.
- **Reason:** a player who holds the key expects one change. With repeats, the final state
  depends on the time of the hold and on the repeat rate of the system.
- **Visible to the client:** yes, only when the player holds the key past the repeat delay.
- **Bug reference:** none.
- **Test:** a differential test sends no repeat of the key of Toggle GUI, or it does not compare
  the hidden HUD after a repeat.

### CDBG-DEV-005: The order of two chords in one frame is unspecified

- **Rule:** CDBG-CHD-002, edge cases.
- **Reference:** the client handles each key event at once, in the order of the events. Thus
  F3 + H and then F3 + D remove the debug message of F3 + H from the chat log.
- **Reason:** mcrs reads the key events of a frame as one batch. Each chord acts in its own
  system, so the order of two chords in one frame is not kept.
- **Visible to the client:** yes, only when two chords occur in one frame, and one of them is
  F3 + D. The debug message of the other chord can stay after the clear.
- **Bug reference:** none.
- **Test:** a differential test does one chord in each frame, or it does not compare the chat
  log after two chords in one frame.

---

## 8. Unresolved

None.
