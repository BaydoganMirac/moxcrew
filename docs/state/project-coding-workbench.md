# Project coding workbench

Updated: 2026-12-06.

Open a project map to switch between Map, Code, Teams and Decisions. Git projects
show a branching map with linked worktrees, coding activity, teams and decision
counts. Positions are retained for the project during the desktop session. Project
work, imported resources and exact file outputs remain available.

Code queues work in a linked worktree and starts it through the existing Codex
controls. The run list reflects recorded local states and times. Read Git changes
to inspect a bounded patch and untracked filenames. The patch represents the
current worktree against HEAD (the staged index before the first commit), not a
specific agent run. Reading does not stage files, require a remote, execute configured
Git filters or add test outcomes. Teams shows actual dependency, role and run states,
and uses the existing team preparation, start and owner approval controls. Decisions
shows the existing project ledger, versioned sources and explicit owner decisions.

Scope is read on demand for the active Project. It uses recorded work and team
bindings, so relinking a worktree does not reassign prior work. Scoped queue and
start actions check the link at execution time. Existing event versions and the
Cloud projection remain in place. Worktree patches stay in the desktop session.

## Release

The [0.13.4 Public Preview](https://github.com/BaydoganMirac/moxcrew/releases/tag/v0.13.4)
is available for Linux x64 as a Deb and an AppImage. Both packages launched and
closed normally with isolated profiles. Public downloads matched the verified
SHA-256 manifest. Windows, macOS and Linux ARM64 are available from 0.13.3 while
native 0.13.4 builds for those platforms remain pending.

## Verification

- The desktop suite passed 302 tests. Native Linux window captures cover Map,
  Code, Teams and Decisions at 1280×880 and Code at 800×560.
- Scoped Host checks cover staged and unstaged changes, untracked names, disabled
  Git filters, unchanged index, decision acceptance and worktree relinking.
- A local Codex protocol peer exercised a queued start, completed work, checked CSV
  bytes and a real Git patch. An installed stable Codex 0.174.0 could not launch
  app-server because its SQLite directory was read-only in the test environment.
- Workspace checks reproduced two earlier process-reaping timeouts in
  `provider_extraction`. All five extraction checks passed after the test runner
  reaped orphaned fixture children. The repository has no release workflows.
- The Linux x64 Debian test package built from `c803d47` was unpacked and its
  executable matched the release build. It presented a native window and closed
  normally in a disposable profile. Native macOS and Windows installer checks
  remain pending.

[Plan](../plans/0113-project-workbench.md) · [ADR 0060](../decisions/0060-project-coding-workbench.md)
