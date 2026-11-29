# Message jump

A message jump opens the messages panel on a given message instead of on the
latest ones; the message it lands on is the jump target (see "Messages" in
[GLOSSARY.md](../../GLOSSARY.md)).

## Entry points

- **Global search**: `Enter` on a row of the "Messages" section jumps to the
  found message, in its chat or in its forum topic (see
  [global-search.md](global-search.md)).

A jump to the message a reply answers and to the original of a forwarded
message is RTG-83.

## What the panel shows

- **A loaded target** only takes the selection: nothing is reloaded.
- **A target that is not loaded** replaces the loaded history with the
  messages around it. The panel shows "Loading messages..." until they arrive.
- The target is placed in the middle of the panel, with messages above and
  below it. It is marked by the selection alone.
- The message cache is neither read nor written: it holds the latest messages
  of a chat, and a jump window is not that.
- **A target that is gone** (deleted, or not in the chat any more): the chat
  opens on its latest messages and a "Message not found" notification is
  shown. A load that fails shows the usual error state.

## History around the target

After a jump the loaded history does not reach the latest messages of the
chat. It grows in both directions as the selection moves:

- up, as in any chat: an older page is loaded when the selection comes within
  five messages of the top;
- down, the same way: a newer page is loaded right after the jump and then
  whenever the selection comes within five messages of the bottom, until a
  page brings nothing newer. From then on the history reaches the latest
  messages and the chat behaves as if it had been opened the usual way. The
  page asked right after the jump is what tells a target close to the end of
  the chat from one deep in its history.

While the history does not reach the latest messages:

- **New messages** are not added to the panel and the selection does not move;
  the unread counter of the chat grows as usual.
- **An update of the chat** (an edit, a deletion, a new message) reloads the
  part of the history around the selected message. The selection and the
  scroll position stay where they are; when the selected message is deleted,
  the selection moves to the next one.
- **`G`** drops the loaded history and loads the latest messages; the
  selection lands on the newest one. There is no separate hotkey to go back.
- **Sending a message** does the same: the panel returns to the latest
  messages and shows the message being sent below them.
- **Reading**: every loaded message is marked as read, as in any chat.
  Messages newer than the loaded ones stay unread.
- **Leaving**: the position is not remembered. Opening the chat from the chat
  list again shows its latest messages.

## Refresh of a chat at its latest messages

An update of a chat that shows its latest messages reloads the latest 50 and
joins them to what is loaded: older pages loaded above them stay, and so does
the selection. The loaded history is replaced as a whole in two cases, where
joining would leave a gap: the first load over a cached preview, and latest
messages that no longer reach the loaded ones (more than a page arrived at
once).

## TDLib integration

`getChatHistory` and, for a forum topic, `getForumTopicHistory` take
`from_message_id`, `offset` and `limit`. With `offset = 0` they return
messages from `from_message_id` towards older ones; a negative `offset` adds
`-offset` newer messages. `limit` is at most 100, `offset` at least -99, and
`limit >= -offset`.

RTG does not rely on whether `from_message_id` itself is part of a result:
pages are joined by message id, and a jump target counts as found only when
it is in the window.

| Part of the history | Call |
| --- | --- |
| Latest messages | `from_message_id = 0`, `offset = 0`, paginated up to the limit |
| Older page | `from_message_id` = the oldest loaded message, `offset = 0`, paginated |
| Around a message | `from_message_id` = the message, `offset = -25`, `limit = 50`: the message with about as many newer messages as older ones |
| Newer page | `from_message_id` = the newest loaded message, `offset = -50`, `limit = 50`; only messages above it are kept |

- TDLib may return fewer messages than asked. An older page is therefore
  asked for right after a jump too, when the target came back close to the
  top of its window.
- The end of the history in a direction is known only by a page that brings
  nothing: an empty older page, a newer page with no message above the newest
  loaded one.
- `getChatHistory` does not fail for a message that is not in the chat: it
  returns its neighbours. A jump target is gone when it is absent from the
  window loaded around it.
- A page carries the message it was asked from. It is joined to the loaded
  history only when that message is still its oldest (or newest) one, so a
  page asked before a jump never lands in the history loaded by the jump.
