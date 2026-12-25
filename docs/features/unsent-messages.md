# Unsent messages

Telegram can refuse a message after TDLib has queued it: say, the chat does
not allow media. Such a message is an unsent message. A lost connection does
not make one: TDLib waits for the connection, and the message stays
`sending...`. A send TDLib refuses to queue at all is not one either: nothing
is left in the chat (for a file, see "Failure" in
[send-attachments.md](send-attachments.md)).

This covers every outgoing message TDLib queues: text, voice messages,
attachments and forwarded messages.

## What the user sees

- **Mark** — the message stays in the chat with all its content, and its
  `sending...` status gives way to `not sent` in the error colour. The mark
  stays until the message is deleted, also after a restart.
- **Status bar** — at the moment of the refusal: `Message not sent: <reason>`.
  The reason is Telegram's own error message, shown as is. The line appears
  whichever chat is open and does not name the chat.
- **Message input** — nothing goes back into the input: the text or caption
  stays in the unsent message, and a draft typed meanwhile is kept.

## What can be done with an unsent message

- It can be copied (`y`), deleted (`dd`) and its file opened.
- It cannot be replied to, edited or reacted to, like a message that is still
  being sent. Forwarding it says "Message is not sent".
- There is no resend: delete the message and send it again by hand.

## TDLib integration

- The mark comes from the message itself: `sendingState` of
  `messageSendingStateFailed` maps to `MessageStatus::NotSent`. TDLib keeps
  failed messages in its database, so the mark survives a restart.
- `updateMessageSendFailed` carries the refusal. Its `error.message` goes into
  the status bar, and the chat is reloaded: the failed message has a new id.
- `resendMessages` is not used.
