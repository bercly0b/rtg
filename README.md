<p align="center">
  <b>English</b> | <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <img src="docs/assets/logo/rtg-logo-tile-512.png" alt="RTG logo" width="128">
</p>

<h1 align="center">RTG — Telegram TUI client in Rust</h1>

<h3 align="center">
  Fast, vim-like terminal Telegram client (TUI/CLI), built on TDLib and ratatui.
</h3>

<div align="center">

[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Built with ratatui](https://img.shields.io/badge/built%20with-ratatui-success)](https://github.com/ratatui/ratatui)
[![Powered by TDLib](https://img.shields.io/badge/powered%20by-TDLib-blue)](https://github.com/tdlib/td)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/bercly0b/rtg)](https://github.com/bercly0b/rtg/releases/latest)

</div>

RTG is a fast, keyboard-driven, cross-platform Telegram client for the
terminal, written in Rust on top of
[TDLib](https://core.telegram.org/tdlib). It runs on Linux, macOS and Windows. It strips Telegram down to its core — chats and messages. That's it. No stories. No
ads. No notifications. Enjoy the silence.

RTG also comes with a CLI for AI agents: Claude Code, Codex and others can read
and send your messages through `rtg agent`.

<p align="center">
  <img src="docs/assets/readme-demo.gif" alt="RTG demo: browsing the Telegram chat list with vim-like keys, searching chats, reading and sending messages, reacting to a message and viewing chat info in the terminal" width="800">
</p>

## Features

- Chat list with unread counters, folders and archive
- Search: quick search in the chat list, global search across chats, contacts and messages, search inside the open chat
- Forum topics
- Read, send, reply to, edit, delete and copy messages
- Forward messages to other chats
- Write long messages in your own editor (`$VISUAL` / `$EDITOR`)
- Reactions
- Message buttons of bots: press them from a popup that follows the bot's rows and redraws when the bot changes them
- Voice messages, recorded with `ffmpeg`
- Send files from a built-in file picker
- Download and save files, with a size limit for auto-download
- Open attachments and links in your own apps (mailcap-style handlers)
- Chat and message info
- Single-column layout for narrow windows: only the chat list or the open chat, switched on automatically or with a key
- Vim-like keys, every one remappable
- Built-in updater: `rtg update`
- [Agent commands](docs/AGENT-COMMANDS.md): let an agent such as Claude Code or Codex read and send your messages through `rtg agent`

## Installation

RTG runs on Linux, macOS and Windows.

### Install script

macOS and Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/bercly0b/rtg/releases/latest/download/rtg-tui-installer.sh | sh
```

Windows, in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/bercly0b/rtg/releases/latest/download/rtg-tui-installer.ps1 | iex"
```

The script puts `rtg` into `~/.cargo/bin` and adds it to your `PATH`. Archives
for each platform and checksums are in the
[latest release](https://github.com/bercly0b/rtg/releases/latest).

### Homebrew

```bash
brew install bercly0b/rtg/rtg
```

### Cargo

```bash
cargo install --locked rtg-tui
```

This builds `rtg` from source and needs a Rust toolchain.

### Linux requirements

`rtg` needs Ubuntu 24.04 or newer (glibc 2.39) and the libc++ runtime:

- Ubuntu 24.04: `sudo apt install libc++1 libc++abi1`
- Ubuntu 26.04 and newer: `sudo apt install libc++1 libc++abi1 llvm-libunwind1`

Building with Cargo also needs the libc++ headers:
`sudo apt install libc++-dev libc++abi-dev`.

### Windows notes

`rtg` runs on 64-bit Windows 10 and 11 (x86_64); use it in
[Windows Terminal](https://aka.ms/terminal).

- `rtg` needs the
  [Microsoft Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe),
  which most systems already have.
- Recording voice messages needs a command of your own: `ffmpeg` has no
  default microphone on Windows. Find the name of yours with
  `ffmpeg -list_devices true -f dshow -i dummy` and put it into the config:

  ```toml
  [voice]
  record_cmd = "ffmpeg -f dshow -i audio='Microphone (Realtek Audio)' -c:a libopus -b:a 32k {file_path}"
  ```
- Building with Cargo needs the MSVC build tools.

## Getting started

1. Run `rtg`.
2. On the first run, enter your phone number and the code Telegram sends you,
   then your two-step verification password if you have one.
3. Press `?` to see the hotkeys.

`rtg logout` signs you out and removes the local session.

## Hotkeys

Everywhere:

| Key | Action |
| --- | --- |
| `?` | Show the hotkeys |
| `L` | Switch between one and two columns |
| `U` | Install the update |
| `q` | Quit |

In the chat list:

| Key | Action |
| --- | --- |
| `j` / `k` | Next / previous chat (e.g. `3j` moves down 3 chats) |
| `gg` | First chat |
| `Enter` / `l` | Open the chat |
| `/` | Quick search: jump to a chat of the list by its title |
| `s` | Global search across chats, contacts and messages |
| `f` | Pick a folder or the archive |
| `A` | Archive or unarchive the chat |
| `r` | Mark the chat as read |
| `I` | Chat info |

In an open chat:

| Key | Action |
| --- | --- |
| `j` / `k` | Next / previous message (e.g. `3k` moves up 3 messages) |
| `G` | Last message |
| `gd` | Jump to replied or forwarded message |
| `s` | Search the messages of the chat |
| `P` | Pinned messages of the chat |
| `h` / `Esc` | Back to the chat list |
| `i` | Write a message |
| `r` | Reply to the message |
| `e` | Edit the message |
| `f` | Forward the message to a chat |
| `dd` | Delete the message |
| `y` | Copy the message |
| `R` | React to the message |
| `b` | Message buttons |
| `l` | Open the attachment |
| `o` | Open a link from the message |
| `A` | Attach a file |
| `v` | Record a voice message |
| `D` | Download the file |
| `S` | Save the file to Downloads |
| `m` | Message info |

While writing a message, `Enter` sends it and `Shift+Enter` starts a new line.
`Ctrl+G` opens the text in your editor (`$VISUAL`, then `$EDITOR`, then `vi`):
save and quit to bring it back into the message.

Inside tmux, `Shift+Enter` works only with extended keys turned on in
`tmux.conf`; without them it sends the message:

```tmux
set -s extended-keys on
set -s extended-keys-format csi-u
set -as terminal-features 'xterm*:extkeys'
```

`xterm*` is matched against the `TERM` of the terminal tmux runs in. Reload the
config, then detach and attach again.

The full list is in RTG itself: press `?`.

## Configuration

RTG reads its configuration from `~/.config/rtg/config.toml`, on Windows from
`%APPDATA%\rtg\config.toml` (or `$XDG_CONFIG_HOME/rtg/config.toml` if set).
The file is optional.

```toml
[download]
max_auto_download_size = "10MB"

[open]
"audio/*" = "mpv {file_path}"
"image/*" = "imv {file_path}"

[attach]
dirs = ["~/Downloads", "~/Documents"]

[keys]
quit = "Q"
delete_message = "xx"
```

| Section | What it sets |
| --- | --- |
| `[logging]` | Log level and how many log files to keep |
| `[telegram]` | Your own Telegram API credentials |
| `[voice]` | The command that records voice messages |
| `[attach]` | Where the file picker looks for files |
| `[download]` | The size limit for auto-download |
| `[open]` | Apps that open attachments, by MIME type |
| `[updates]` | The daily check for a newer release |
| `[layout]` | One column or two |
| `[agent]` | What agent commands may do |
| `[keys]` | Hotkeys |

See [`config.example.toml`](config.example.toml) for the full reference.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before
opening a pull request — it also covers building from source — and check the
[open issues](https://github.com/bercly0b/rtg/issues) for areas that need help.

If you like RTG, give it a star — it helps other people discover the project.
Lists such as [awesome-rust](https://github.com/rust-unofficial/awesome-rust) only
accept projects with enough stars.

## License

[MIT](LICENSE)
