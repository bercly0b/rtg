# Pinned messages

RTG shows the pinned messages of the open chat, or of the open forum topic:
the header says how many there are, and a popup lists them and jumps to the
chosen one (see "Pinned message" and "Pin indicator" in
[GLOSSARY.md](../../GLOSSARY.md)). Pinned chats of the chat list are another
thing.

Pinning and unpinning are not available in RTG.

## The pin indicator

`📌 N` at the right end of the first row of the messages panel header, where
N is the number of pinned messages of the chat or of the open topic.

- Without pinned messages, and until Telegram has said how many there are,
  the header has no indicator.
- When the panel is narrow the chat title is cut; the indicator stays whole.
- The number is asked for when the chat or topic opens, and again whenever a
  message of the chat is pinned or unpinned. Deleting a pinned message does
  not change it until then.
- The chat list and the topic list have no indicator.

## Opening the popup

`P` in the messages panel (rebindable as `show_pinned_messages`) opens the
popup.

- With a forum topic open, only the pinned messages of that topic are listed.
  In the topic list the key does nothing.
- In a chat known to have no pinned messages the popup does not open: "No
  pinned messages" is shown in the status bar.
- In a secret chat the popup does not open: "Pinned messages are not
  available in secret chats" is shown in the status bar.

## The popup

- The title is "Pinned messages", or "Pinned in" and the name of the topic.
- The messages are listed newest first. A row is the sender and the date on
  one line and the text on the next one, as in
  [in-chat search](in-chat-search.md); an own message is from "You".
- `j` / `k` and the arrow keys move the selection.
- `Enter` jumps to the selected message and closes the popup.
- `q` and `Esc` close the popup.

The list is loaded anew every time the popup opens: nothing is remembered. A
page holds 20 messages, and the next page is loaded when the selection
reaches the last row.

- "Loading…" stays under the list until the awaited page arrives.
- A failed load closes the popup with "Could not load pinned messages" in the
  status bar.
- A list that turns out to be empty closes the popup with "No pinned
  messages".
- A message unpinned or deleted while the popup is open stays in the list.

## Enter

A message jump within the open chat or topic (see
[message-jump.md](message-jump.md)): a loaded message takes the selection, a
message that is not loaded replaces the history with the messages around it,
a deleted one gives "Message not found". The pinned message is marked by the
selection alone.

## TDLib integration

- The number: `getChatMessageCount(chat_id, topic_id, filter =
  searchMessagesFilterPinned, return_local = false)`.
- The list: `searchChatMessages(chat_id, topic_id, query = "", sender_id =
  null, from_message_id, offset = 0, limit = 20, filter =
  searchMessagesFilterPinned)`, paged by `next_from_message_id` as in in-chat
  search.
- `topic_id` is `messageTopicForum` for an open forum topic, null otherwise.
- `updateMessageIsPinned` for the open chat asks for the number again. The
  update does not name a topic, so an open topic recounts on any pin change
  in its forum.
- Secret chats are left out: messages cannot be pinned there, and
  `searchSecretMessages` does not support `searchMessagesFilterPinned`. A
  secret chat is told from a private one by its TDLib chat type
  (`chatTypeSecret`).

## Out of scope

Pinning and unpinning a message, "unpin all", a mark on the pinned message in
the history, `gd` on the "pinned a message" service message.
