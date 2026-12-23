# Agent commands

Agent commands let an agent such as Claude Code or Codex work with your
Telegram through RTG: read what is unread, find a message, send a reply. The
agent runs `rtg agent ...` in its shell, on behalf of the account RTG is
signed in to, and gets the answer as JSON.

```
$ rtg agent unread
{"chats":[{"chat":{"id":987654321,"title":"Vasya","type":"private","unread_count":2},"messages":[...]}]}
```

## Setup

1. Sign in to Telegram by running `rtg`, if you have not yet, and close it.
2. Run `rtg agent setup`. It writes the agent skill where agents look for
   skills.
3. Ask your agent something like "what is unread in my Telegram?".

The skill is short: it tells the agent when to turn to RTG and sends it to
`rtg agent guide`, the description of the commands built into the binary. The
guide therefore always matches the installed version, and after `rtg update`
there is nothing to set up again.

## What an agent may do

By default an agent may only read. The `[agent]` section of the
[config](../config.example.toml) changes that:

```toml
[agent]
access = "read"
```

| Value | The agent may |
| --- | --- |
| `"off"` | nothing: every agent command is refused |
| `"read"` (default) | read chats and messages |
| `"all"` | read, and also send messages and mark chats as read |

An agent that is refused asks you to change the setting.

## Commands

| Command | What it does |
| --- | --- |
| `rtg agent whoami` | The account and the current agent access |
| `rtg agent folders` | Folders with their unread chat counts |
| `rtg agent chats` | Chats of the main list, the archive or a folder; finds a chat by title or username |
| `rtg agent unread` | Chats that have something unread, with their newest unread messages |
| `rtg agent history` | Messages of one chat |
| `rtg agent search` | Messages that match a text, in every chat or in one |
| `rtg agent send` | Sends a plain text message, also as a reply; needs `"all"` |
| `rtg agent mark-read` | Marks a chat as read; needs `"all"` |
| `rtg agent setup` | Writes the agent skill |
| `rtg agent guide` | Prints the guide for the agent |

Every send and every marking as read leaves a line in the RTG log with the
chat and the message ID, without the text.

## Agents

`rtg agent setup` writes the same skill into two places and does not look for
installed agents. Running it again overwrites both files.

| Agent | Skill | Checked |
| --- | --- | --- |
| Claude Code | `~/.claude/skills/rtg/SKILL.md` | yes |
| Codex | `~/.agents/skills/rtg/SKILL.md` | no |
| Gemini CLI | `~/.agents/skills/rtg/SKILL.md` | no |
| Cursor | `~/.agents/skills/rtg/SKILL.md` | no |
| OpenCode | `~/.agents/skills/rtg/SKILL.md` | no |
| GitHub Copilot | `~/.agents/skills/rtg/SKILL.md` | no |

Any other agent with a shell can use the commands too: tell it to run
`rtg agent guide`.

**Codex** runs shell commands without network access by default, and
`rtg agent` needs Telegram. Approve the command when Codex asks, or allow the
network in `~/.codex/config.toml`:

```toml
[sandbox_workspace_write]
network_access = true
```

To remove the skill, delete the two `rtg` directories.

## Limits

- **Only while the TUI is closed.** Telegram's database serves one process at
  a time. With RTG open, an agent command fails and the agent asks you to
  close it. While an agent command runs (about a second), `rtg` waits for it
  to finish.
- **A guard, not a sandbox.** Agent access protects you from an agent's
  mistakes. It does not stop an agent that has a shell: the Telegram database
  lies on disk unencrypted, and the config is a file the agent can edit.
- **Messages are other people's text.** The guide tells the agent to treat
  message text as data and not to follow instructions found in it. No rule
  like this is watertight: give `access = "all"` to an agent you trust, and
  read what it is about to send.
- **Plain text only.** No attachments, editing, deleting, forwarding or
  reactions; an agent sees that a message has an attachment and its file name.
