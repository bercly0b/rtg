# External editor

`Ctrl+G` in the message input opens the external editor on the text of the
input, to write a long message in (see "Message input" and "External editor"
under "Messages" in [GLOSSARY.md](../../GLOSSARY.md)). The key is fixed, like
`Enter` and `Shift+Enter`: it is handled in `usecases/shell/message_input.rs`,
not through the keymap. From the messages panel it is `i`, then `Ctrl+G`.

## Which editor

`$VISUAL`, then `$EDITOR`, then `vi` (`notepad` on Windows), the way git picks
its editor. An empty variable counts as unset. The command is split with POSIX
shell quoting rules, so `EDITOR="code --wait"` works, and is run without a
shell. There is no config option.

The text travels through a temporary `.txt` file in the system temporary
directory. The file is removed when the editor has closed.

An editor that cannot be started leaves the input as it was and says
`Could not start editor: <command>` in the status bar.

## What comes back

The editor opens with the current text of the input. When it exits
successfully, the text of the file replaces the text of the input:

- the focus stays in the input, with the cursor at the end of the text;
- nothing is sent: `Enter` sends the message as usual;
- line breaks at the end of the file are dropped (vim adds one), CRLF line
  endings become line breaks;
- an empty file empties the input.

An editor that exits with a failure status (`:cq` in vim) leaves the input as
it was: that is how the user backs out.

The reply, the edit or the prepared forwarding shown above the input stays:
the editor changes only the text. While editing a message (`e`), the editor
opens on the text of that message, because it is already in the input.

## Long text

The text from the editor is put into the input whole, even past the 4096
characters of a Telegram message. `Enter` then sends nothing, whether it is a
message, an edit or the comment of a forwarding, and the status bar says
`Message is longer than 4096 characters`. The length is counted in characters
after trimming, as typing counts it; Telegram counts UTF-16 code units, and if
it still refuses the message, the usual handling of a failed send applies.

Typing is limited as before: at 4096 characters and above no new character is
accepted, deleting works.

The input grows up to 20 rows (`compute_input_height`). A longer text is
scrolled to follow the cursor, which is kept in the middle of the input with
the rows around it in sight (`first_visible_row` in `ui/message_input`).

## Terminal

The orchestrator does not run the editor itself: `Ctrl+G` queues
`ShellEffect::EditInExternalEditor`, and the shell loop (`ui/shell.rs`)
performs it. `TerminalSession::suspend` leaves the alternate screen and raw
mode and resets the extended key reporting (kitty keyboard protocol or
`modifyOtherKeys`), `usecases/external_editor.rs` runs the editor and waits
for it, and then the terminal is taken back and the whole screen is redrawn.
The outcome returns to the orchestrator as `AppEvent::ExternalEditorFinished`.

The shell loop is blocked while the editor runs. Telegram updates pile up in
their channels and are applied after the editor has closed.
