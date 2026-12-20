# Hotkey System

RTG uses a centralized keymap module for all hotkey handling. This document
explains the architecture and how to add new hotkeys.

## Architecture

```
Terminal input (crossterm)
        |
    map_key_event()             src/ui/event_source/mod.rs
        |
    KeyInput { key, ctrl }      src/domain/events.rs
        |
    handle_event()              src/usecases/shell/mod.rs
        |
    Keymap::resolve()           src/domain/keymap/mod.rs
        |
    Action + u64 multiplier     src/domain/keymap/action.rs 
        |
    key_dispatch (once)         src/usecases/shell/key_dispatch.rs
```

### Key modules

| Module | Layer | Responsibility |
|--------|-------|----------------|
| `domain/keymap/` | domain | `Action` enum, `KeyPattern`, `Keymap` (resolve + defaults) |
| `usecases/shell/key_dispatch.rs` | usecases | Maps `Action` to orchestrator calls |
| `usecases/shell/mod.rs` | usecases | Routes `InputKey` events through `Keymap::resolve()` |
| `infra/config/app_config/mod.rs` | infra | `KeysConfig` for user overrides from TOML |
| `ui/help_popup.rs` | ui | Renders help popup from `Keymap::help_groups()` |

### Contexts

Hotkeys are context-aware. The `KeyContext` enum defines where a binding applies:

- **`ChatList`** — active when the chat list panel has focus.
- **`ForumTopicList`** — active when the chat list panel has focus and shows
  the topics of a forum instead of the chats.
- **`Messages`** — active when the messages panel has focus.
- **`Global`** — active in all contexts (ChatList + ForumTopicList + Messages).

`ShellState::key_context()` picks the context, for key handling and for the
help popup alike.

`MessageInput` is handled separately (raw text input, not hotkeys) in
`usecases/shell/message_input.rs`: `Enter` sends the message, `Shift+Enter`
inserts a line break, `Ctrl+G` opens the text in the external editor (see
[features/external-editor.md](features/external-editor.md)). These keys are
fixed: they are not in the keymap and cannot be rebound.

`Shift+Enter` is indistinguishable from `Enter` until the terminal is asked to
report modified keys, so `TerminalSession` requests it at startup and resets it
on teardown: `DISAMBIGUATE_ESCAPE_CODES` (kitty keyboard protocol) when
`supports_keyboard_enhancement()` reports support, otherwise xterm
`modifyOtherKeys=2` (`ESC[>4;2m`). Terminals that honour neither report a plain
`Enter`, which still sends the message.

tmux implements no kitty keyboard protocol, so the `modifyOtherKeys` path is
used there. tmux forwards the request only when it is configured for extended
keys, and crossterm parses only the `csi-u` form: the `tmux.conf` lines are in
the Hotkeys section of the [README](../README.md#hotkeys).

### Sequences

Key sequences like `dd` (delete message) are handled by `Keymap::resolve()`.
When the first key of a sequence is pressed, the keymap enters a **pending**
state. If the next key completes the sequence within the timeout (~1 second),
the action fires. Any other key (or timeout) cancels the pending state and
the new key is resolved normally.

### Navigation multipliers

With the default bindings, `12j` moves forward up to twelve items and `5k`
moves back up to five. Counts apply only to the next and previous chat, forum
topic, and message actions. Rebinding an action does not change this behavior.

A count starts with `1`–`9`; `0` can extend a count but cannot start one.
Digits count only when unmodified and no key sequence is pending. A single-key
binding or sequence prefix in the active or global context takes precedence.
Each accepted digit restarts the one-second timeout. A sequence following a
count shares that deadline. An unmatched key, a timeout, or a resolved action
clears the count.

`Keymap::resolve()` returns the action and a `u64` multiplier capped at `1024`,
even for counts too large to fit in a `u64`. The multiplier is `1` if no count
was entered or if the action or context does not permit counts.

The shell dispatches the action once. Only the selection step repeats;
prefetch and pagination checks run after the loop. In messages, reaching a
boundary partway through a count does not show a warning. “Beginning of
messages” and “End of messages” appear only when no step moved in a nonempty
list; the end warning also requires the latest messages to be loaded.

## Adding a new hotkey

### Step 1: Add the action

In `src/domain/keymap/action.rs`, add a variant to the `Action` enum:

```rust
pub enum Action {
    // ...existing variants...
    MyNewAction,
}
```

Strum derives the config name from the variant in snake_case: `MyNewAction`
is displayed and parsed as `my_new_action`. To use a different name, set
`#[strum(serialize = "...")]` on the variant. To keep an old name as an alias,
follow `OpenLink`: `to_string` sets the displayed name and `serialize` adds
the old spelling. Both names work in `[keys]`.

### Step 2: Add the default binding

In the `default_bindings()` function of `keymap/default_bindings.rs`, add a
`KeyBinding`:

```rust
KeyBinding {
    pattern: KeyPattern::single("x"),  // or ::sequence(vec!["g", "g"])
    action: Action::MyNewAction,
    context: KeyContext::Messages,      // or ChatList / ForumTopicList / Global
},
```

### Step 3: Put the action in a hotkey group

The help popup lists hotkeys by hotkey group. In `keymap/help.rs`, add the action to
exactly one group in `HOTKEY_GROUPS`, at the place where its row should appear:
the order of the table is the order of the help popup, whatever key the action
is bound to.

```rust
("Message", &[/* ...existing actions... */ Action::MyNewAction]),
```

An action that is in no group, or in two, fails the
`every_action_belongs_to_exactly_one_hotkey_group` test.

### Step 4: Implement the action

In `src/usecases/shell/key_dispatch.rs`, add a match arm in the appropriate
dispatch function (`dispatch_chat_list_action`, `dispatch_forum_topic_list_action`
or `dispatch_messages_action`):

```rust
Action::MyNewAction => {
    // implementation here
}
```

### Step 5: Tests

1. Add a unit test in `src/domain/keymap/tests/` to verify the binding resolves correctly.
2. Add an integration test in `usecases/shell/tests/` to verify the action
   executes the expected side effects through the orchestrator.

### Step 6: Update the README

Add the hotkey to the Hotkeys tables of `README.md` and `README.ru.md` (see
"Documentation rules" in [AGENTS.md](../AGENTS.md) for the keys that stay out).

### Step 7: Verify

```sh
mise run quality
```
