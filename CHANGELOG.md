# Changelog

User-visible changes in each RTG release. Releases up to v0.1.14 are listed on
[GitHub Releases](https://github.com/bercly0b/rtg/releases).

## 0.5.0 - 2026-12-30

- Press the message buttons of bots: `b` on a message opens them in a popup.
- A renamed chat shows its new name right away, in the chat list and over the open chat.
- Open the chat info of a forwarded message's original sender: `I` on a forwarded message now asks whose info to show.

## 0.4.0 - 2026-12-26

- Open the chat from its chat info popup with `Enter`.
- Voice messages can be recorded on Windows: set `[voice] record_cmd` with the name of your microphone (see the Windows notes in the README).
- Attach a file from any directory by typing its path (`/…` or `~/…`) in the file picker; a path to a directory shows its files.
- Use noticeably less memory: about 40 MB instead of about 100 MB after start on an account with 1350 chats.
- A message Telegram refuses to send is now marked `not sent` in the chat, and the status bar shows Telegram's reason.
- Copying a message (`y`) now reaches the clipboard on Wayland, and a failed copy is reported instead of passing silently.

## 0.3.0 - 2026-12-23

- Show the RTG paper plane logo on the start screen instead of the RTG lettering.
- Show chat info with `I` in an open chat that has no messages, or whose messages are loading or failed to load.
- Add agent commands, which an agent such as Claude Code or Codex runs while the TUI is closed and which answer in JSON: `rtg agent whoami` (the signed-in account), `rtg agent folders` (the folders with their unread chat counts), `rtg agent chats` (the chats of the main list, the archive or a folder; finds a chat by title or username) and `rtg agent history` (the messages of a chat, page by page).
- Add the `[agent] access` option, which sets what agent commands may do: `"off"`, `"read"` (the default) or `"all"`.
- Add the agent command `rtg agent unread`: the unread digest of the main list, the archive or a folder, with the newest unread messages of each chat.
- Add the agent command `rtg agent search`: finds messages by text in every chat or in one, page by page.
- Add the write commands `rtg agent send` (sends a plain text message, also as a reply, and reports the messages that were unread) and `rtg agent mark-read`. They work only with `access = "all"` in the `[agent]` section.
- Add `rtg agent setup`, which writes the agent skill for Claude Code (`~/.claude/skills/rtg/`) and for agents that read `~/.agents/skills/` (Codex, Gemini CLI, Cursor, OpenCode, Copilot), and `rtg agent guide`, which prints the description of the agent commands for the installed version. How to set an agent up: `docs/AGENT-COMMANDS.md`.
- Mark scam and fake chats and chats with strangers in the chat list.

## 0.2.0 - 2026-12-20

- Open a chat by its username from global search: type `@username` or paste a `t.me/username` link, even for someone outside your chats and contacts.
- Write long messages in your own editor: `Ctrl+G` in the message input opens `$VISUAL` / `$EDITOR`.
- The message input scrolls to keep the cursor in sight when the text is longer than the input.
- A message longer than 4096 characters is not sent, and the status bar says why.
- The file picker finds files by itself and no longer needs `find`; `[attach] list_cmd` is now optional and replaces the built-in search.
- RTG runs on Windows (x86_64): install it with the PowerShell installer or `cargo install`. Recording voice messages is not supported there yet.
- Scroll the chat info, message info and help popups with `j` / `k` or the arrow keys when they do not fit on the screen.

## 0.1.22 - 2026-12-13

- Chats no longer stop updating after someone replies to a message that RTG cannot read.
- See the pinned messages of a chat or forum topic: a row under the chat header says how many there are, and `P` lists them and jumps to the chosen one.
- Send an image as a file, without compression: `Ctrl+D` in the file picker sends the selected file as a document.
- Forward a message: `f` on a message, open the chat to forward it to, add a comment if you like and press `Enter`.

## 0.1.21 - 2026-12-06

- Search the messages of the open chat or forum topic with `s` in the messages panel.
- Type a count before a navigation key to move several chats, forum topics, or messages at once (for example, `3j` moves down three).
- `U` shows each step of the update in the status bar: `Checking for updates...`, then `Updating to v0.2.0...` only when a newer release is found.
- When `U` installs nothing, the reason (`rtg 0.1.14 is up to date`, an error, the command to run instead) stays for 10 seconds where the update notice is.
- The update notice hides a minute after it appears and comes back on the next start.
- `U` on a Homebrew, crates.io or source install now checks for a newer release first and says `is up to date` when there is none, instead of always printing the update command.
- Panel headers take two rows above a line and line up with the content on the left: the chat list shows its name and how many chats are unread, an open chat shows its name and its status below.
- The chat list header no longer shows the number of loaded chats; the main list is named `All chats`.
- An open forum topic shows the topic name with the forum name below it, and the topic list counts unread topics.
- The `-- All Chats --` divider appears only under pinned chats.
- The messages panel has no `Messages` header while no chat is open.
- The topic list shows a topic as read as soon as it is opened.

## 0.1.20 - 2026-11-29

- Global search: `s` in the chat list looks through the whole account and Telegram for chats, contacts and messages, and opens what you pick.
- The `/` search is now called quick search. If you remapped it in `[keys]`, rename `search_chats` to `quick_search`: the old name is no longer read.
- Global search: `Enter` on a found message opens its chat on that message, with the history around it, instead of on the latest messages. `G` returns to the latest messages.
- A new message in the open chat no longer drops the older messages loaded above and no longer moves the selection to the end.
- Long file names wrap onto the next lines instead of pushing a file's download status and size off the screen; the file name now comes last in the file details.
- Single-column layout: in a window narrower than 100 columns RTG shows only the panel that has focus, the chat list or the open chat, over the whole width.
- `L` switches between one and two columns until RTG is closed; `[layout] columns` in the config fixes the layout (`"auto"`, `"one"` or `"two"`).
- Jump from a reply to the message it answers, and from a forwarded message to its original, with `gd`.

## 0.1.19 - 2026-11-21

- RTG signs in without asking for `api_id` and `api_hash`: your own API credentials are no longer required. Credentials already in `config.toml` keep working and take precedence.
- The help popup lists hotkeys in groups with headings, and a rebound hotkey keeps its place in the list.
- Fixed the help popup showing chat list hotkeys while the forum topic list is open.
- The chat info popup estimates the registration year of an account from its user ID (`~2019`) when Telegram does not give the exact date.
- The `Registered` row of the chat info popup moved to the Profile block and is always shown.

## 0.1.18 - 2026-11-17

- Show the chat info popup from an open chat: `I` on a message shows who sent it, and a message with mentions first asks whether to show its sender or one of the mentioned.
- The message info popup moved from `I` to `m`.
- Look at a file before sending it: `Ctrl+L` in the file picker opens the selected file with the system opener, and the picker stays open.
- Videos, audio files and GIFs sent from the file picker now play in the recipient's client instead of arriving as plain files. Durations, frame sizes and audio tags are read with `ffprobe`; without it the file is still sent, just without them.
- See how much of a file you are sending has been uploaded: the message shows `sending=42%` while the file uploads.
- Send files from the file picker: `A` in an open chat lists local files newest first, typing filters them, `Enter` sends the selected one. Images go as photos, everything else as documents; the text in the input becomes the caption.
- Choose what the file picker lists with `[attach] dirs` and `[attach] list_cmd` in the config.

## 0.1.17 - 2026-11-13

- Open the chat behind an `@username` mention: mentions in messages are highlighted like links, and `o` on a message opens its link or mention.
- Pick what to open when a message holds several links or mentions: `o` shows a list of them.
- The `open_link_in_browser` key action is now `open_link_or_mention`; the old name keeps working in the config.
- Status bar no longer draws a contrasting stripe on light terminal themes; it uses the terminal background.

## 0.1.16 - 2026-11-11

- Install from crates.io with `cargo install --locked rtg-tui`.
- See the number of unread chats next to each list in the folder picker (`f`).

## 0.1.15 - 2026-11-07

- Press `U` in RTG to install an update in the background; the status bar asks you to restart once it is installed. A Homebrew or crates.io install shows its update command instead.
- Install RTG with Homebrew: `brew install bercly0b/rtg/rtg`.
