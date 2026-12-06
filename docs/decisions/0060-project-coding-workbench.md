# ADR 0060 · Project coding workbench

Accepted on 2026-12-06 in the owner-approved desktop implementation.

The native project map provides Code, Teams and Decisions destinations for the
selected Project. Project bindings scope existing work items and coding teams.
Coding uses the existing registered worktree and Codex task commands. The local
Git reader only accepts a currently linked worktree ID. Its output is transient
and describes the worktree at read time, since multiple runs and owner changes
can touch it. A decision only cites explicit, exact project sources and uses the
existing owner approval actions. No change to durable events or the Cloud API
is needed.
