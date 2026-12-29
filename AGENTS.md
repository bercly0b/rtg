# AGENTS Rules (RTG)

## Project context

RTG is a terminal-first Telegram client in Rust (CLI + TUI).

Primary engineering direction: build in a Rust-way / Rust-like style.

Project structure and module layout guide: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Agent instruction principles

1. Think before coding:
   - no hidden assumptions — if the task is unclear, stop and ask;
   - state assumptions explicitly before starting implementation;
   - if there are several valid interpretations, show the options instead of silently picking one;
   - if a simpler approach exists, propose it — pushback against the original framing is allowed.

2. Simplicity first:
   - write the minimum code that solves the task; nothing speculative;
   - no features beyond what was requested;
   - no abstractions for one-off code;
   - no "flexibility" or "configurability" that was not asked for;
   - no handling for scenarios that cannot happen;
   - sanity check: "would a senior engineer call this overcomplicated?" — if yes, simplify.

3. Surgical changes:
   - touch only what the task requires; clean up only your own mess;
   - code and tests that your change leaves reachable only from tests are your own mess:
     delete them in the same pull request;
   - do not "improve" neighbouring code, comments, or formatting in passing;
   - do not refactor code that is not broken;
   - match the existing style even if you would write it differently;
   - every changed line must directly relate to the request.

4. Goal-driven execution:
   - turn tasks into verifiable goals and loop until verified;
   - "add validation" → write tests for invalid input first, then make them pass;
   - "fix a bug" → write a test reproducing the bug first, then fix it;
   - for multi-step tasks, build a plan with a `step → verify` checkpoint at each step.

## Workflow rules

1. Before starting any development task:
   - if current branch is `main`, create a feature branch first;
   - recommended naming: `feature/<short-task-name>`.

2. Test and quality gate is mandatory:
   - every code change must be covered with tests;
   - after finishing a task, run the full quality gate locally: `mise run quality`
     (gates are defined in [mise.toml](mise.toml) and are the same ones CI runs).

3. Telegram API implementation rule:
   - before implementing features that interact with Telegram API, review `tdlib-rs` and TDLib documentation;
   - follow the TDLib approach — do not invent custom abstractions or workflows; use TDLib models, update handling, and interaction patterns as intended by the library;
   - choose and document the most suitable TDLib integration approach for the task scope.

4. Commit after development task completion:
   - after finishing a development task (implementation + tests/quality gate), create a git commit;
   - commit messages must be written in English.

5. Changelog in every pull request (the required `changelog` check enforces it):
   - a pull request with user-visible changes adds a fragment `changelog.d/<issue-or-branch>.md`:
     one or more English list items written for users, e.g. `- Archive chats from the chat list.`;
   - a pull request without user-visible changes (docs, refactoring, CI, tests) is opened
     with the `no-changelog` label: `gh pr create --label no-changelog`;
   - how fragments reach the release notes: [docs/RELEASES.md](docs/RELEASES.md).

6. Link every pull request to its ticket:
   - right after creating a pull request for a ticket, link it to that ticket as a resource
     (see "Link a pull request" in [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md));
   - a comment with the URL does not count, and the task is not finished until the link is there.

## Documentation rules

1. `docs/` is for project-wide, high-level documentation (module organization, hotkey conventions, architectural decisions, etc.).
2. `docs/features/` is for feature-specific documentation (design docs, implementation plans, behavior specs).
3. Any text that introduces the project (a description, a heading, an announcement, a catalogue submission) follows [docs/NAMING.md](docs/NAMING.md).
4. A user-visible change keeps the README in step, in the same pull request. `README.md` and `README.ru.md` change together, section for section.
   - Hotkeys: adding, changing or removing a default hotkey updates the Hotkeys tables. The forum topic list keys and the list refresh keys (`R`) stay out of the tables.
   - Configuration: every new or changed option is described in `config.example.toml`. The README changes only when a whole config section appears, disappears or changes its purpose (a row of the sections table).
   - Features: a capability that no existing Features item covers gets a new item; an improvement to a listed capability changes nothing. When it is unclear which one a change is, ask the user.

## Rust engineering style

1. Keep layer boundaries clear (`ui`, `domain`, `usecases`, `infra`, `telegram`).
   The ast-grep rules in `ast-grep/rules/` enforce them (see "Enforced boundaries" in
   [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)); fix the dependency instead of
   weakening or ignoring a rule.
2. Files stay within the size limits: 400 lines in `src/` outside `tests/` directories,
   1000 lines inside them (ast-grep rules `file-max-lines` and
   `test-file-max-lines`, see "Size limits" in
   [docs/MODULE-DECOMPOSITION.md](docs/MODULE-DECOMPOSITION.md)). Split a file that
   grows past its limit. Never add a file to the `ignores` of
   `ast-grep/rules/file-max-lines.yml` on your own: ask the user first.
3. Avoid mixing business logic with infrastructure details in one module.
4. Every `#[allow(...)]` carries `reason = "..."` (enforced by
   `clippy::allow_attributes_without_reason`); prefer fixing the warning over
   suppressing it.
5. Dependencies must pass `cargo deny check` (policy in `deny.toml`: RustSec
   advisories, licences, sources); prefer updating or replacing a crate over
   adding an exception, and give every exception a `reason`.
6. No comments that restate what the code does, doc comments included: a comment
   explains a non-obvious *why*. Do not copy the restating comments of
   neighbouring code.

## UI principles

1. Optimistic UI: display the result of a user action immediately without waiting for the server response; resolve the actual request in the background (e.g., show a sent message instantly, confirm delivery asynchronously).
2. Performance and speed are a priority: prefer fast paths in architecture and implementation decisions; minimize latency visible to the user.

## Agent skills

### Issue tracker

Issues live in a self-hosted Kaneo (project `rtg`, tickets `RTG-<n>`), accessed via the Kaneo MCP server. See `docs/agents/issue-tracker.md`.

### Triage labels

Five-label vocabulary (`needs-grilling`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`) as workspace labels in Kaneo; triage and grilling change labels only, never the issue's state. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: root `GLOSSARY.md` + `docs/adr/`, created lazily. See `docs/agents/domain.md`.
