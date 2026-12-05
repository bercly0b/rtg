# In-chat search

In-chat search looks through the messages of the open chat, or of the open
forum topic, for those that match a query, and shows what was found in a
popup (see "Search" in [GLOSSARY.md](../../GLOSSARY.md)). Global search
(`s` in the chat list) looks through the whole account instead, see
[global-search.md](global-search.md).

## Opening the popup

`s` in the messages panel (rebindable as `in_chat_search`) opens the popup.

- With a forum topic open, only that topic is searched. In the topic list
  the key does nothing.
- In a secret chat the popup does not open: "Search is not available in
  secret chats" is shown in the status bar.

## The popup

It is the popup of global search in a second mode, so the keys are the same:

- any character goes into the query, `Backspace` erases the last one;
- `Ctrl+J` / `Ctrl+K` and the arrow keys move the selection;
- `Enter` jumps to the selected message;
- `Esc` closes the popup.

What differs:

- The title is "Search in" and the name of the chat or of the topic.
- The results are one list of messages, newest first, with no section title.
- A row is the sender and the date on one line and the text on the next one,
  the same preview and date format as in global search. The chat is not
  named; the sender always is, and an own message is from "You".
- The match is not highlighted and the number of matches is not shown.
- There are no filters by sender or by message type.

## When Telegram is asked

As in global search: the request is sent once the user has stopped typing for
about 300 ms, a page holds 20 messages, the next page is loaded when the
selection reaches the last row, and an empty query shows an empty popup.

"Searching…" stays under the results until the request has answered; "Nothing
found" replaces it when nothing matched. A failed request is reported in the
status bar as "Could not search messages".

## Enter

A message jump within the open chat (see [message-jump.md](message-jump.md)):
a loaded message takes the selection, a message that is not loaded replaces
the history with the messages around it, a deleted one gives "Message not
found". There is no way back to where the search started; `G` leads to the
latest messages.

## The remembered search

`Enter` and `Esc` close the popup, but the query, the results and the
selection are remembered: the next `s` shows the popup as it was, and asks
Telegram nothing until the query is edited. An answer that arrives while the
popup is closed is kept as well.

The search lives as long as its chat or topic stays open:

- **Forgotten** on `h` / `Esc` to the chat list or to the topic list, even if
  the same chat is opened again, and on moving to another chat (`gd`, a
  mention, global search).
- **Kept** across a message jump within the chat, `G` and sending a message.

## TDLib integration

`searchChatMessages(chat_id, topic_id, query, sender_id = null,
from_message_id, offset = 0, limit = 20, filter = null)`:

- `topic_id` is `messageTopicForum` for an open forum topic, null otherwise.
- `from_message_id` is 0 for the first page, then the `next_from_message_id`
  of the page before; 0 in an answer means the last page.
- `total_count` is not used.
- The method does not search secret chats for a query (that takes
  `searchSecretMessages`), which is why the popup does not open in them. A
  secret chat is told from a private one by its TDLib chat type
  (`chatTypeSecret`).

## Out of scope

Search across a whole forum from its topic list, filters by sender and by
message type, search in secret chats, "next / previous match" keys in the
history, highlighting the match.
