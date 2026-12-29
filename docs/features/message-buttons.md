# Message buttons and the button picker

Message buttons are the buttons a bot attached to one message; the button
picker is the popup that shows and presses them (see "Messages" in
[GLOSSARY.md](../../GLOSSARY.md)). A reply keyboard is not message buttons and
is not shown.

## In the message list

A message with message buttons has a line of its own under it, in bold
yellow: `[(b)uttons]`. The line names the key bound to `show_message_buttons`;
with another key, say `x`, it reads `[buttons (x)]`.

`b` on the selected message opens the button picker. On a message without
buttons it shows "Message has no buttons".

## The button picker

- The grid keeps the bot's rows. The buttons of a row share the width
  equally; a label that does not fit is cut with `…`. The popup is as wide as
  its content needs, up to the usual popup width.
- When the window is too low for all the rows, the grid shows the rows around
  the selected one and scrolls with it.
- `h`/`l` move along a row, `j`/`k` between rows. The selection stops at the
  edges; in a shorter row the column is cut to the row's length.
- The line under the grid tells the whole label of the selected button and
  what pressing it does.
- `Enter` presses the selected button; `Esc`, `q` and `b` close the popup.

| Button | `Enter` |
|--------|---------|
| callback | asks the bot; the popup stays open |
| link | opens the link like `o`; the popup closes |
| copy text | copies the text like `y`; the popup closes |
| user | opens the chat info popup of the user; the popup closes |
| login link, web app, callback with password, game, payment, inline query | shown muted; "Not supported: …" in the status line |

## Callback buttons

- The press runs in the background behind "Waiting for the bot's answer...",
  which stays in the status line until the answer comes; the popup is not
  blocked.
- The text of the bot's answer goes to the status line, also when the bot
  asked for an alert. The URL of an answer is ignored: only game buttons
  have one.
- "The bot did not answer" is shown when the request fails, which includes a
  bot that never answers the press.

## When the bot changes the buttons

Bots page through content by replacing the buttons of a message. The new
buttons are put into the message wherever it is shown, and an open button
picker of that message redraws in place with the selection in the same row
and column, cut to the new rows.

When the buttons are removed or the message is deleted, the picker closes
with "Message buttons are no longer available".

## TDLib

- Message buttons are `replyMarkupInlineKeyboard` in `message.reply_markup`.
- A callback press is `getCallbackQueryAnswer` with `callbackQueryPayloadData`.
- New buttons come with `updateMessageEdited`, whose `reply_markup` replaces
  the old one. The update is applied to the message directly: reloading the
  history would miss a message on an older page.
