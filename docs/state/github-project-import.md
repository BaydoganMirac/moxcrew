# GitHub project import

Updated: 2026-12-06.

Available in the [0.13.5 Linux x64 Public Preview](https://github.com/BaydoganMirac/moxcrew/releases/tag/v0.13.5).

Projects and the empty Code screen offer a GitHub repository picker. It shows the
active GitHub.com account from GitHub CLI. The owner can page through accessible
repositories, filter the current page, and select a local parent folder. Import
rechecks the account and exact repository ID, then clones or reuses the matching
checkout. Registration and project linking use the existing local Host receipts.

The picker reports missing setup, unavailable repositories, occupied folders and
changed project scope. If a project changes during a clone, the worktree can be
linked from a new request. The GitHub CLI holds credentials. Repository listings
stay in desktop memory. The local workspace records its display name and path.
Cloud workspace projections carry opaque aliases.

## Verification

- The desktop suite covers the picker at the 800×560 minimum viewport. The
  checkout also rendered in native Linux windows at 800×560 and 1280×880.
- Host fixtures verify private metadata, scoped import and retry, changed
  accounts, occupied folders and project changes during cloning.
- A signed-in GitHub.com CLI session returned private repository metadata. A
  separate public repository cloned through the Host and accepted a coding task
  in the selected project. Private cloning was exercised with a fixture.

The browser-based GitHub App connection and remote repository operations are
planned follow-ups in the [implementation plan](../plans/0114-github-project-import.md).

[ADR 0061](../decisions/0061-local-github-project-import.md)
