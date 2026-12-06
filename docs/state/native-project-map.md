# Native project map

Updated: 2026-12-06

The desktop opens a full-width map from a project row. At normal widths, the selected Project in Chat also has a map entry. The map shows its imported resources, work and outputs. The map's three sections move with a pointer or arrow keys, and the positions are retained for that project during the desktop session. The narrow-window layout stacks them in reading order.

The resource panel reuses the native resource reader. The work panel shows local crew and task projections and opens the project-crew surface. The dedicated output reader uses the same exact-version preview, review, export and revision paths as Output Studio. `Ctrl/Cmd+K` on the map returns to the selected project's composer.

The [coding workbench](project-coding-workbench.md) adds direct Code, Teams and
Decisions views and a branching layout for Git projects.

Verification uses disposable profiles and the native Linux build. The desktop suite covers project scope, foreign and mismatched output reads, bounded map placement and project-isolated drag behavior. Framebuffer captures cover the map at 1280×880 and 800×560 and the dedicated output reader at 1280×880.

The desktop suite passed all 301 tests. The complete workspace run passed the core unit suite and reproduced two process-reaping timeouts in `provider_extraction`. A concurrent retry saw a persistence-fixture lock error, and that persistence case passed in isolation. Clippy passes with the existing core `needless_bool` warnings excluded on Rust 1.100.1.

[Implementation plan](../plans/0112-native-project-map.md) · [ADR 0059](../decisions/0059-native-project-map.md)
