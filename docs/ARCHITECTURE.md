# Architecture

The map of `src/` — layers, dependencies, and where new code belongs.

## Architectural layers

```
┌──────────────────────────────────────────────┐
│              main.rs / app.rs / cli.rs       │  Entry points & dispatch
├──────────────────────────────────────────────┤
│                                              │
│   ┌───────┐   ┌──────────┐   ┌───────────┐   │
│   │  ui/  │   │ usecases/│   │ telegram/ │   │
│   │       │◄──┤          │──►│           │   │
│   │Render │   │Orchestr. │   │TDLib impl │   │
│   │Events │   │Traits    │   │Adapters   │   │
│   │Widgets│   │Dispatch  │   │Mappers    │   │
│   └───┬───┘   └────┬─────┘   └─────┬─────┘   │
│       │            │               │         │
│       └────────────┼───────────────┘         │
│                    ▼                         │
│             ┌────────────┐                   │
│             │  domain/   │                   │
│             │            │                   │
│             │ Entities   │                   │
│             │ State      │                   │
│             │ Events     │                   │
│             └────────────┘                   │
│                    ▲                         │
│             ┌──────┴─────┐                   │
│             │   infra/   │                   │
│             │            │                   │
│             │ Config     │                   │
│             │ Logging    │                   │
│             │ Storage    │                   │
│             │ Errors     │                   │
│             └────────────┘                   │
└──────────────────────────────────────────────┘
```

**Dependency direction**: `domain/` depends on nothing. `usecases/` depends on `domain/` and defines trait ports. `telegram/` and `ui/` implement or consume those ports. `infra/` provides cross-cutting support (config, logging, storage).

### Enforced boundaries

`mise run ast-grep` (part of `mise run quality`) fails on these, with rules in
[`ast-grep/rules/`](../ast-grep/rules/):

| Rule | What it enforces |
|------|----------|
| `domain-no-outer-layers` | `domain/` does not import `usecases`, `telegram`, `ui`, `infra`, `app` or `cli` |
| `tdlib-only-in-telegram` | `tdlib_rs` is used only in `telegram/` |
| `jiff-only-in-local-time` | `jiff` is used only in `domain/local_time.rs` |
| `tui-only-in-ui` | `ratatui` and `crossterm` are used only in `ui/` |
| `file-max-lines` | a file in `src/` outside a `tests/` directory is at most 400 lines |
| `test-file-max-lines` | a file inside a `tests/` directory is at most 1000 lines |

The last two are size limits rather than layer boundaries; they and their
list of exceptions are described in
[`MODULE-DECOMPOSITION.md`](MODULE-DECOMPOSITION.md#size-limits).

Each rule has valid and invalid examples in `ast-grep/rule-tests/`. When a rule
changes, update its snapshot with `ast-grep test --update-all` and review the diff.

## Layer descriptions

### `domain/` — Pure types, no I/O

Core entities, state machines, enums, events. Zero external dependencies, no I/O, no framework imports.

Examples: `ChatSummary`, `Message`, `ShellState`, `AppEvent`, `MessageCache`, `ChatListState`.

### `usecases/` — Business logic and orchestration

Application workflows, use case functions, trait definitions (ports) for external dependencies, background task dispatching. Traits defined here act as contracts — they describe *what* the application needs without specifying *how*.

Examples: `ListChatsSource` trait, `send_message()`, `ShellOrchestrator`, `TaskDispatcher`.

### `telegram/` — TDLib integration

Implements usecase-layer traits using TDLib. TDLib client wrapper, type mappers (TDLib → domain), update monitors, pagination helpers.

Examples: `TelegramAdapter`, `TdLibClient`, `tdlib_mappers/`, `TelegramChatUpdatesMonitor`.

### `ui/` — Terminal interface (ratatui)

TUI rendering, custom widgets, event source adapters, visual styles. Consumes domain state, produces `AppEvent`s.

Examples: `view/` (layout), `chat_message_list/` (widget), `styles/`, `event_source/`, `message_rendering/`.

### `infra/` — Infrastructure and cross-cutting concerns

Configuration loading, logging setup, file system paths, error types, secret redaction, stubs for testing, external tool wrappers.

Examples: `config/`, `StorageLayout`, `logging.rs`, `secrets.rs`, `stubs.rs`.

## Entry points

| File | Role |
|------|------|
| `main.rs` | Binary entry point. Declares top-level modules, parses CLI args, installs panic hooks, delegates to `app::run()`. |
| `app.rs` | Application dispatch. Routes between `Run` (TUI startup), `Logout`, `Update` and `Agent` flows. Composition root. `app/agent.rs` runs one agent command as a one-shot process. |
| `cli.rs` | CLI argument definitions (clap). Subcommands: `Run` (default — launch TUI), `Logout` (disconnect and clear session), `Update` (self-update, see [`features/self-update.md`](features/self-update.md)), `Agent` (agent commands, see [`features/agent-commands.md`](features/agent-commands.md)). |

When adding a new top-level command or changing the startup sequence, start from `cli.rs` → `app.rs`.

## TDLib client lifecycle

`TdLibClient::close()` follows the TDLib shutdown protocol: it sends `close`,
waits for `AuthorizationState::Closed` (TDLib's signal that databases are
flushed) and joins the update loop thread, which exits right after forwarding
that state. It blocks for at most `CLOSE_TIMEOUT` and is a no-op on repeated calls.

- **Run**: once the shell is gone (its monitors are stopped and joined on
  drop), `app.rs` closes TDLib through `TelegramAdapter::close()`, regardless
  of how many `Arc` clones background tasks still hold.
- **Logout**: `logout_and_reset()` closes TDLib (`LogoutSession`) first and
  removes its data only after `Closed`; if TDLib does not close, the data is
  kept and logout fails.

## Module conventions

Module decomposition, file layout, and test layout — see
[`MODULE-DECOMPOSITION.md`](MODULE-DECOMPOSITION.md). Engineering style and
workflow rules live in [`AGENTS.md`](../AGENTS.md).

- **Trait ports** live in `usecases/`; implementations in `telegram/` or `infra/`.
- **Stubs for testing**: every trait used for DI should have a stub/mock (see `infra/stubs.rs`).

## Secrets

Login codes, 2FA passwords, session tokens and free-form backend messages
(which may carry fragments of them) are secrets. The rules for the sign-in flow:

1. The 2FA password is read without echo (`AuthTerminal::prompt_secret`).
2. Secrets never reach terminal output, logs, errors or panic payloads; the
   panic hook redacts secret-like fragments.
3. A transient backend failure shows a safe error code and guidance, never the
   backend's message text.
4. An error code from outside is sanitized before it is shown.

The redaction helpers live in `infra/secrets.rs`. Tests check that secret-like
strings from backend errors do not appear in terminal output.

## Where to put new functionality — decision guide

1. **New domain concept** (entity, state, event type) → `domain/`
2. **New workflow / use case** (orchestration, business rule) → `usecases/`
3. **New Telegram API interaction** → `telegram/`
4. **New visual component or screen** → `ui/`
5. **New config option, storage path, external tool** → `infra/`
6. **New CLI subcommand** → `cli.rs` + handler in `app.rs`
7. **Crosses multiple layers?** → Define the trait in `usecases/`, implement in the appropriate layer, wire in `app.rs` / `usecases/bootstrap/`.
