# ADR 0059 · Native project map

Accepted on 2026-12-06.

Projects gain a full-width map with direct entry points for resources, work and
outputs. Sections describe the selected project. Connectors show navigation order
and imply no file-level provenance. Output selection opens a dedicated reader
using the current project, work item, path and exact hash.

Chat remains the task intake and revision editor defined in [ADR 0047](0047-chat-centered-project-context.md).
The map opens from Projects or Chat. Start and review use the native views and
local Host authority already in place. Section positions are scoped to a project
for the desktop session. The first slice introduces no new persisted profile
fields or protocol methods.
