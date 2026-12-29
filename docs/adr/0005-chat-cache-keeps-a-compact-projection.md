# The chat cache keeps a compact projection, not the TDLib `Chat`

`TdLibCache` stores a `CachedChat` for every chat: id, title, type, positions, unread counters, the read-outbox id, a "stranger" flag and a short summary of the last message (id, date, direction, sender id, preview text). `upsert_chat` still takes the TDLib `Chat` and converts it on the way in, `get_chat` returns the projection. We chose this because the full `Chat` made the chat table the largest allocation of the process, while its readers use nine of its fields.

The facts behind it (RTG-165, rtg 0.3.0 on macOS arm64, an account with about 1350 chats, chat list only):

- `size_of::<tdlib_rs::types::Chat>()` is 15 720 bytes, of which the inline `last_message` takes 11 016. A hash map keeps its values inline, so the table of 2048 slots was one 32 MB allocation, plus about 26 MB of buffers freed while it doubled, which macOS took back only after a minute of idling.
- With the projection the physical footprint after start went from 96 MB to 37 MB, the live heap from 65 MB to 27 MB, the RSS from 124 MB to 66 MB.

## Considered Options

- **`Box<Chat>` in the map.** Rejected: the table shrinks, but each chat still owns its 15.7 KB on the heap, about 21 MB in total for the same account.
- **No cache, `getChat` per chat.** Rejected: the chat list is built before the first paint, and one TDLib call per chat is what the cache was added to avoid.

## Consequences

- The rule "use TDLib models" in `AGENTS.md` governs how rtg talks to TDLib: requests, updates, the order of events. It does not prescribe the form in which rtg keeps its own copy of the data. The cache is still filled and kept fresh by TDLib updates only.
- A reader that needs a field the projection lacks adds the field to `CachedChat` and to the update handler that keeps it fresh; it does not put the whole `Chat` back. A test holds `size_of::<CachedChat>()` under 512 bytes.
- The last message preview is computed when the message is written to the cache, not when the chat list is built. It is not truncated, since `rtg agent` returns it as is.
- Code that needs the full chat (the chat info popup, for one) asks TDLib with `getChat` and does not go through the cache.
- Users and supergroups follow the same rule (RTG-167). `CachedUser` keeps the first and last name, the first active username, the `UserStatus`, the bot flag and the scam and fake marks; `CachedSupergroup` keeps `is_forum`, the first active username and the same two marks. `upsert_user` and `upsert_supergroup` take the TDLib types; a reader that falls back to `getUser` converts the answer at once, so readers see one type. Tests hold `CachedUser` under 128 bytes and `CachedSupergroup` under 64. `size_of::<tdlib_rs::types::User>()` is 856 bytes, plus about 1.2–1.4 KB on the heap for a user with a photo; `Supergroup` is 248 bytes. Measured on rtg 0.4.0, macOS arm64, the same account, 25 seconds after start: the physical footprint went from 38.8 MB to 33.5 MB, the live heap from 25.6 MB to 22.7 MB, the RSS from 68 MB to 63 MB; the user table shrank from 1744 KB to 208 KB.
