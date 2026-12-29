# RTG

RTG is a terminal-first Telegram client. This glossary fixes the words used for its domain concepts.

## Distribution and updates

**Install channel**:
The way RTG got onto a user's machine: the release installer, Homebrew, or crates.io.
_Avoid_: install method, install source

**Release installer**:
The install channel that RTG owns: a one-command script that fetches a build from a GitHub Release. The script is a shell script on Linux and macOS and a PowerShell script on Windows; both are the same install channel.
_Avoid_: binary install, standalone install, install.sh

**Update check**:
RTG finding out that a newer release exists and telling the user about it.
_Avoid_: auto-update, update notification

**Update notice**:
The status bar line that names a newer release and the command that installs it; what the update check shows the user.
_Avoid_: update hint, update banner, update notification

**Self-update**:
RTG replacing its own installed files with a newer release; only possible for the release installer channel.
_Avoid_: auto-update, upgrade

## Chat info

**Chat info popup**:
The overlay that shows what is known about a chat and about whoever stands behind it.
_Avoid_: modal, profile, chat info modal

**Info template**:
The fixed set and order of rows the chat info popup uses for one kind of chat: User, Bot, Group or Channel.
_Avoid_: layout, field set

**Stranger**:
A non-contact who wrote first and whom Telegram still offers to report, block or add.
_Avoid_: non-contact, unknown user

**Account info**:
What Telegram reveals about a stranger: the country of their phone number, when they registered, and when they last changed their name or photo.
_Avoid_: new-contact card, widget

**Registration estimate**:
RTG's own guess at when an account was registered, derived from its user ID; not data from Telegram, unlike the registration date in account info.
_Avoid_: approximate date, guessed date, account age

## Panels and layout

**Chat list panel**:
The panel that shows the current chat list, or the topics of a forum once one is opened.
_Avoid_: left panel, sidebar

**Messages panel**:
The panel that shows the messages of the open chat together with the field for writing one.
_Avoid_: right panel, chat panel, conversation

**Panel header**:
The rows at the top of a panel that say what is open in it.
_Avoid_: title, top bar, caption

**Two-column layout**:
The arrangement in which the chat list panel and the messages panel are visible side by side.
_Avoid_: split view, wide mode

**Single-column layout**:
The arrangement in which only the panel that has focus is visible and takes the whole width.
_Avoid_: compact mode, narrow mode, zen mode, hidden chat list

## Chat lists

**Chat list**:
The set of chats the chat list panel shows at a time: the main list, a folder, or the archive.
_Avoid_: view, tab, directory

**Main list**:
The chat list of every chat that is not archived, shown to the user as "All chats".
_Avoid_: all chats, inbox

**Archive**:
The chat list of chats moved out of the main list. Every chat is in exactly one of the main list and the archive; the archive is not a folder.
_Avoid_: archive folder, archived folder

**Folder**:
A user-defined chat list that picks chats from both the main list and the archive.
_Avoid_: directory, filter

**Archiving**:
Moving a chat from the main list into the archive; the reverse is unarchiving.
_Avoid_: hiding

**Folder picker**:
The popup that switches the chat list panel between the main list, the folders and the archive.
_Avoid_: folder selector, directory selector

**Unread chat count**:
The number of chats in a chat list that have something unread; it counts chats, not messages.
_Avoid_: unread counter, unread badge, unread messages

**Pinned chat**:
A chat the user fixed at the top of a chat list, in the list's "Pinned" section; not a pinned message.
_Avoid_: pin, favourite

**Warning mark**:
The sign in a chat's row of the chat list panel that says Telegram marked the chat as scam or fake, or that the chat is with a stranger.
_Avoid_: badge, label, flag

## Search

**Quick search**:
Moving the selection to the next chat of the current chat list whose title holds the query; it shows no results and asks Telegram nothing.
_Avoid_: chat search, local search, filter

**Global search**:
Looking through the whole account and Telegram itself for chats, contacts and messages that match the query, and showing what was found.
_Avoid_: Telegram search, API search, full search

**In-chat search**:
Looking through the messages of the open chat, or of the open forum topic, for those that match the query, and showing what was found.
_Avoid_: chat search, message search, local search

**Username lookup**:
Finding the one chat that holds exactly a given username; unlike global search, it finds nothing merely similar.
_Avoid_: username search, resolve

## Messages

**Sender**:
Whoever sent a message into a chat: a user, or a chat itself — a channel for its posts, a group for an anonymous admin.
_Avoid_: author

**Message jump**:
Opening the messages panel on a given message instead of on the latest ones.
_Avoid_: go to message, scroll to message, open at message

**Jump target**:
The message a message jump lands on.
_Avoid_: anchor, focused message, highlighted message

**Forwarding**:
Sending an existing message into a chat so that it keeps its original sender, shown as "Forwarded from"; not a copy.
_Avoid_: sharing, resending, reposting

**Original sender**:
Whoever sent the message that was forwarded: a user, a group or a channel. Telegram may give only their name.
_Avoid_: author, forward author

**Pinned message**:
A message marked as pinned in a chat or in a forum topic; not a pinned chat.
_Avoid_: pin, pinned post

**Pin indicator**:
The row under the messages panel header that says how many pinned messages the open chat or forum topic has.
_Avoid_: pin badge, pin counter

**Mention**:
An `@username` in the text of a message that points at a user, a bot, a group or a channel.
_Avoid_: username link, tag, handle

**Link**:
An address in the text of a message that opens in the browser.
_Avoid_: URL, hyperlink

**Link picker**:
The popup that asks what to open when a message holds more than one link or mention.
_Avoid_: link selector, target picker

**Info picker**:
The popup that asks whose chat info popup to show when a message offers more than its sender: the sender, the original sender or one of the mentioned.
_Avoid_: info selector, sender picker

**Message info popup**:
The overlay that shows what is known about one message: its sender, its reactions, who read it and when it was edited.
_Avoid_: message details, message info modal

**Message buttons**:
The buttons a bot attached to one message, in rows; pressing one does not send anything into the chat. They can come in any chat, not only in a chat with a bot.
_Avoid_: bot buttons, inline keyboard, inline buttons

**Button picker**:
The popup that shows the message buttons of one message, laid out in the bot's rows, and presses the chosen one.
_Avoid_: button selector, buttons popup, keyboard popup

**Reply keyboard**:
The buttons a bot gives a chat in place of the user's keyboard; pressing one sends its text as a message. Not message buttons.
_Avoid_: custom keyboard, bot keyboard, bot menu

**Message input**:
The field at the bottom of the **Messages panel** where the user writes a message before sending it.
_Avoid_: input, compose box, composer

**External editor**:
The user's own text editor, which RTG opens to write the text of the **Message input** in.
_Avoid_: $EDITOR, vim, compose popup

## Attachments

**Attachment**:
A local file the user sends into a chat, as opposed to a file that arrived inside a message.
_Avoid_: upload, outgoing file

**Attachment kind**:
The form in which Telegram receives an attachment: photo, video, audio, animation or document.
_Avoid_: native type, media type, send mode

**File picker**:
The popup that lists local files and lets the user choose the attachment to send.
_Avoid_: file selector, file browser, attach dialog

**File list command**:
An optional external command that tells the file picker which local files exist, in place of RTG looking through the folders itself; it only names files, RTG finds out the rest about them itself.
_Avoid_: file lister, engine, finder

## Hotkeys

**Hotkey**:
A key or a short sequence of keys that triggers one action in the panel that has focus.
_Avoid_: keybinding, shortcut, key mapping

**Help popup**:
The overlay that lists the hotkeys available in the panel that has focus.
_Avoid_: help menu, help modal, help screen

**Hotkey group**:
A named set of hotkeys that serve the same purpose, shown together under one heading in the help popup; every hotkey belongs to exactly one group.
_Avoid_: section, category, keybinding group

## Telegram API access

**API credentials**:
The `api_id` and `api_hash` pair under which RTG presents itself to Telegram as an application; not what a user signs in with.
_Avoid_: app credentials, API keys, Telegram keys

**Built-in credentials**:
The API credentials that ship with RTG, so a user can sign in without getting their own.
_Avoid_: default credentials, shared credentials, embedded keys

**Own credentials**:
The API credentials a user got from Telegram themselves and gave to RTG; they take precedence over the built-in credentials.
_Avoid_: custom credentials, personal keys, user credentials

## Agents

**Agent**:
A program driven by a language model that works with Telegram through RTG on the user's own machine and on the user's behalf.
_Avoid_: bot, AI, assistant, LLM

**Agent command**:
A command RTG offers to an agent in place of the TUI: it does one thing, answers in a form meant for a program, and exits.
_Avoid_: CLI command, JSON command, agent API, agent interface, agent mode

**Write command**:
An agent command that changes what the user or other people see: sending a message, marking a chat as read. Every other agent command only reads.
_Avoid_: mutation, write action, unsafe command

**Agent access**:
The user's choice of how much agent commands may do: nothing, reading only, or reading and write commands.
_Avoid_: permission, access level, agent mode, read-only mode

**Agent skill**:
The short note RTG puts where an agent looks for its skills; it says when to turn to RTG and sends the agent to the agent guide.
_Avoid_: plugin, prompt, integration

**Agent guide**:
The description of the agent commands that RTG itself prints for an agent, so it always matches the installed version.
_Avoid_: manual, help, reference, docs

**Unread digest**:
The chats of a chat list that have something unread, each together with its unread messages, given in one answer.
_Avoid_: unread summary, inbox, what's new

**Missed message**:
A message that a write command marked as read although the agent may never have seen it.
_Avoid_: skipped message, unseen message
