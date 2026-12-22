# Agent commands run only while the TUI is closed

RTG is getting commands that let a local AI agent read and send messages as JSON, on behalf of the account already signed in (RTG-121). Each such command is a one-shot process: it takes `rtg.lock`, starts TDLib on the same database the TUI uses, answers and closes TDLib. While the TUI is open the command fails at once with its own exit code. We chose this because a TDLib database belongs to exactly one process, and every way around that costs far more than the first iteration is worth.

The facts behind it: TDLib takes an exclusive lock on `td.binlog`, has no read-only or shared mode, and two instances on copies of one database get `AUTH_KEY_DUPLICATED` and the session is terminated by the server.

## Considered Options

- **Requests through the running TUI** over a local socket (a named pipe on Windows). Keeps the agent working next to an open TUI, but needs a server, a protocol and a transport for three operating systems inside the TUI process. Postponed, not rejected.
- **A long-lived process per agent session** (an MCP server owning TDLib is one). Rejected: it holds the lock for the whole session, so the TUI cannot be opened for as long as the agent works.
- **A daemon owning TDLib**, with the TUI and the commands as its clients. Rejected for now: it puts a process boundary between `ui` and `telegram` and adds a background process to manage on three operating systems.
- **A separate session for the agent** in its own database directory. Rejected: a second sign-in, a second entry in the devices list, and the agent is meant to use the existing sign-in only.

## Consequences

- An agent and the TUI cannot use the account at the same moment. This is deliberate; do not "fix" it by letting a command skip `rtg.lock` or open the database on its own.
- `rtg.lock` records who holds it. A command waits a short time for another command and fails immediately when the holder is the TUI; `rtg run` waits a short time when the holder is a command.
- A command pays a TDLib cold start on every call, and a reading command waits for TDLib to catch up with the server before it answers. Without network it returns an error, not stale data.
- The way to working next to an open TUI stays open as long as three things hold: commands are request-and-response pairs that do not know where Telegram access comes from, "the TUI is open" keeps its own exit code, and no command relies on being the only owner of the database.
