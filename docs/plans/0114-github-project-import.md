# GitHub project import

Status: implementation approved on 2026-12-06.

## First delivery

A project owner can open the GitHub picker from project folders or the Code
screen. Moxcrew checks the existing GitHub CLI sign-in and identifies the active
account. The owner can browse the accessible public and private repositories,
choose a repository and a local parent folder, and import it into that project.
The resulting worktree appears in the Code screen and can be used by the existing
coding task queue. GitHub CLI and Git are optional prerequisites for this route.

```mermaid
flowchart LR
    A[Project folders or Code] -->|Choose from GitHub| B[GitHub repositories]
    B -->|GitHub CLI setup needed| C[Sign in with GitHub CLI and refresh]
    C --> B
    B -->|Select a repository| D[Choose a local parent folder]
    D -->|Import into this project| E[Clone and link the worktree]
    E -->|Applied receipt| F[Linked worktree]
    E -->|Conflict or changed scope| D
```

Verify private metadata in a fixture, exact account and repository identity,
project scope, safe destination handling, retry after a partial import and the
existing Code queue. Keep repository metadata ephemeral. Reuse the current
workspace registration and project link facts.

## Browser connection

Prepare a GitHub App registration with a repository installation picker and
read-only repository metadata and contents permissions. Design native browser
consent, account switching, installation revocation and secure token storage.
Validate the full lifecycle on personal and organization installations before
shipping this connection path. It requires product-owned GitHub App credentials.

## Repository operations

Evaluate branch and change inspection next. Any later remote write such as pushing
a branch or opening a pull request needs an explicit destination and owner action.
