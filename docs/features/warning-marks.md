# Warning marks in the chat list

A chat's row in the chat list panel carries a warning mark when Telegram
marked the chat as scam or fake, or when the chat is with a stranger
(terms: [GLOSSARY.md](../../GLOSSARY.md)).

```
12:40 | Alice Hi, how are you?               ✓✓ •
12:31 | Ivan Petrov Hello, are you sel…    ? [1]
11:05 | Crypto Bonus Get 500 USDT…       scam [3]
```

## Behaviour

| Mark | Colour | Shown when |
|------|--------|------------|
| `scam` | red | Telegram marked the user, bot, supergroup or channel as scam |
| `fake` | red | Telegram marked it as fake |
| `?` | yellow | the chat is with a stranger |

- A row carries one mark, the strongest: `scam`, then `fake`, then `?`.
- The mark is the first of the trailing icons, before `✓✓`, `•`, `[♡]` and
  the unread counter. Its width is reserved: a long title does not push it out.
- Marks are shown in the main list, folders and the archive. The header of the
  open chat and global search do not show them.
- Basic groups never carry a mark: Telegram has no scam or fake data for them.
- `verified` is not shown in the list.
- There is no setting to turn the marks off.

## TDLib integration

No requests are made: everything is read from `TdLibCache` while the chat list
is built (`resolve_chat_metadata`), then mapped by `map_warning_mark`.

- **Scam / fake**: `verification_status` of the `User` behind a private or
  secret chat, or of the `Supergroup` behind a supergroup or channel.
- **Stranger**: `chat.action_bar` is `chatActionBarReportAddBlock`. Telegram
  drops the bar once the user is added to contacts, blocked or answered, and
  the mark goes with it. RTG stores nothing of its own. Other action bars
  (`chatActionBarReportSpam` and the rest) give no mark.

The marks follow TDLib updates without a manual refresh
(`tdlib_client/warning_marks.rs`):

- `updateChatActionBar` is written to the cached chat and redraws the list;
- `updateUser` redraws the list only when the user's scam or fake mark changed;
- `updateSupergroup` already redraws the list.
