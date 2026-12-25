# Forwarding

Forwarding sends an existing message into a chat so that it keeps its original
sender, shown as "Forwarded from" (see "Forwarding" in
[GLOSSARY.md](../../GLOSSARY.md)). One message is forwarded at a time: the
selected one.

## Preparing a forwarding

`f` in the messages panel (rebindable as `forward_message`) asks Telegram
whether the selected message can be forwarded:

- a message that is still being sent is not asked about: "Message is not sent
  yet";
- neither is an [unsent message](unsent-messages.md): "Message is not sent";
- a message Telegram does not let forward, such as protected content or a
  self-destructing message, says "Message cannot be forwarded";
- when the answer does not come: "Message unavailable".

In all four cases the focus stays where it is. The answer is dropped if the
user has moved to another message meanwhile.

A forwardable message becomes the prepared forwarding. It is shown above the
message input as `Forward: <sender>: <text>`, in place of a reply or an edit:
above the input there is only one of the three, `r` and `e` replace a
prepared forwarding and `f` replaces a reply.

## Choosing the chat

After `f` the focus goes where `h` takes it: to the chat list, or to the topic
list when the message lies in a forum topic. The status bar says "Choose a
chat to forward to". There is no special mode: navigation, quick search,
folders, the archive and global search work as usual, and the chat list panel
looks as usual.

Opening a chat or a forum topic while a forwarding is prepared takes the focus
into the message input instead of the messages panel. Nothing is sent yet. A
chat that cannot be written to says so with the texts of the file picker,
"Channel is read-only" or "Topic is closed"; the focus stays in the messages
panel and the forwarding stays prepared for another chat. The chat the message
lies in and Saved Messages are chats like any other.

The forwarding stays at the input until it is sent or dropped, and goes into
the chat where `Enter` is pressed. `Esc` in the input drops it and keeps the
typed text. `Esc` in the chat list or the topic list drops it too and says
"Forwarding cancelled".

## Sending

`Enter` with an empty input sends only the forwarding. With text in the input
the text goes first, as a message of its own, and the forwarding right after
it. The message is forwarded with its author: there is no "copy without the
author" and no "without the caption".

Both messages show up in the chat at once as being sent, the forwarded one
under "Forwarded from" its author. After a forwarding with a comment the
focus stays in the input, as after any sent message; after one without a
comment it returns to the messages panel, since the input was entered only
for the comment.

If Telegram refuses, the status bar says "Message cannot be forwarded" or
"Failed to forward the message", the pending messages are removed, and the
forwarding returns to the input together with the comment if that was not
sent, so that `Enter` retries (after `i`, when the focus has returned to the
messages panel). A comment that did go out stays in the chat.

## TDLib

- `getMessageProperties` → `can_be_forwarded` answers `f`. TDLib has this flag
  on no update, so it is asked for each time, in the background.
- `forwardMessages` with one message id, `send_copy = false` and
  `remove_caption = false` forwards; the forum topic goes in `topic_id`. A
  `null` in place of the returned message means the message cannot be
  forwarded.
- The comment is an ordinary `sendMessage` made by the same background task
  before `forwardMessages`, so the two arrive in order.

## Where the code is

| What | Where |
| --- | --- |
| Prepared forwarding at the input | `ForwardContext` in `domain/message_input_state` |
| `f`, the focus after opening a chat, sending, rollback | `usecases/shell/forwarding.rs` |
| Port to Telegram | `MessageForwarder` in `usecases/forward_message.rs` |
| Background task | `usecases/background/forwarding.rs` |
| TDLib calls | `forward_message` in `telegram/tdlib_client/sending.rs` |
