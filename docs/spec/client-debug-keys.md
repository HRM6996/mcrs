# Debug keys of the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states the debug chords of the vanilla client: the states in which a chord acts,
and the release of the debug modifier after a chord. It states the chord F3 + H, the option
Advanced Tooltips that the chord changes, and the debug message that the chord adds to the chat
log. The document does not prescribe an architecture.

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
- **Chord that acts**: a chord that changes a state of the client or shows a message, as the rule
  of that chord states. A press of a key that is not a chord key, or a chord that its rule ignores
  in the current state, is not a chord that acts.
- **Screen takes a press**: the open screen gives the press a meaning in that screen. Then no
  chord gets the press (CDBG-KEY-002).
- **Advanced Tooltips**: the option of CDBG-TIP-001.
- **Debug message**: the message that a chord adds to the chat log (CDBG-MSG-001).
- **Client system message**: a message that the client makes itself. A message from the server
  is not a client system message.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents". The language keys and their English texts are in
`assets/minecraft/lang/en_us.json` of the client jar.

The observer of each rule is a player in normal play who presses the keys, unless the rule names
another observer. No rule of this document has an observer on the wire. The chord F3 + H sends
no packet.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CDBG-KEY` | a chord, the states in which it acts, and the release of the debug modifier |
| `CDBG-TIP` | the option Advanced Tooltips and the chord F3 + H |
| `CDBG-MSG` | the debug message and the chat log |
| `CDBG-DEV` | the intentional deviations |

### 0.4 Scope

In scope:

- the chord: the press order, the states in which it acts, and the screens that take its key;
- the release of the debug modifier after a chord, and after a press that is not a chord that
  acts;
- the option Advanced Tooltips: its default, its store in the options file, and the chord F3 + H;
- the debug message of F3 + H: its text, its style and the chat log.

Out of scope:

- the other debug chords and their messages. `client-menu.md`, MENU-PAUSE-007, states the chord
  of Escape. `client-game-mode-switcher.md` states the switcher of F3 + F4;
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
     the debug modifier up does.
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
- **Edge cases:** when "Toggle Overlay" and the debug modifier have different keys, this rule
  does not apply. The release of the debug modifier then never shows or hides the debug screen.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: in a world with
the debug screen hidden, do F3 + H and release F3. The debug screen stays hidden. Do F3 + W and
release F3. The debug screen shows. Open the inventory, do F3 + E and release F3. The inventory
closes, and the debug screen hides.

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

## 3. The debug message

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

## 4. Known vanilla quirks

None.

---

## 5. Intentional deviations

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

---

## 6. Unresolved

None.
