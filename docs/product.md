# Moxcrew product brief

Status: working product contract

Updated: 2026-11-08

## One-line promise

Moxcrew turns one goal into an inspectable AI crew, keeping the work, context,
outputs and accepted decisions together in a local-first Project.

## Audience and project model

The owner selected a general-purpose product on 2026-10-19 under
[ADR 0038](decisions/0038-general-purpose-projects.md). Research, writing,
analysis, planning, personal work and software development are example uses;
developer status is not a product requirement.

A Project is a durable goal or body of work, with its context/resources, tasks,
agent work, results and accepted decisions. Project is the main user-facing
container; a separate Workspace hierarchy is not part of the selected basic
flow. A repository or working folder is a resource, not the project's identity.
Decisions include ordinary choices about a project's audience, evidence or
delivery, not only software architecture. Notes and generated suggestions remain
context until explicitly accepted. Decisions stay scoped to their project.

The native [Project map](state/native-project-map.md) provides a full-width view of
resources, work and outputs, with a dedicated reader for the selected file version. The
[project coding workbench](state/project-coding-workbench.md) keeps linked
worktrees, coding tasks, teams, changes and project decisions in that project context. The optional
[GitHub picker](state/github-project-import.md) imports an accessible repository
with the existing GitHub CLI session and links the checked-out worktree locally.

Chat starts with one message box and Send. Mox uses an available local connection
automatically; provider selection is an optional secondary override. An explicit
first Send can create its Project through an exact applied receipt. The resolved
provider first frames the owner's specific problem, desired outcomes, constraints,
unknowns and success criteria, then proposes a provisional ability and crew.
Clarification replies and revisions use the same composer while preserving the
original goal and bounded prior context. Recipes, work modes and roster
configuration are optional planning hints, not the primary execution model.
Actual plans remain inspectable and require explicit preparation and start before
agents execute. The accepted local runtime then evaluates declared success
criteria, can append a bounded task-graph revision when evidence changes the
strategy and stops with a concrete blocker instead of manufacturing success.
When one branch fails, an already prepared review member may evaluate that
terminal evidence and propose a bounded replacement before the mission fails.
New work remains inside the prepared crew, ability, provider, permission and
budget boundary; broader authority returns to the owner.
The bundled-guide recommendation remains available as a labelled alternative.
Files can be attached in the composer; targeted output selections return to the
same conversation. Optional Project tools contain brand guidance, taught skills,
bounded folder/URL triggers, parallel alternatives and inspectable source evidence.
Typed requests for images, bounded batch conversion, podcast edits, checked local
voiceovers, owner-approved translated audio, checked CSV
charts, editable scenario workbooks, evidence-bound structured extraction, video
packages, attributed briefs/action plans, static browser work and interactive outputs enter this same
plan/prepare/start flow.
Batch conversion reports every selected source separately and keeps successful
siblings when one file is malformed. See
[batch image conversion](state/batch-image-conversion.md). Podcast edits turn
explicit ordered source ranges into checked playable audio and output-relative
chapter data; see [podcast editing](state/podcast-editing.md).
CSV chart requests bind exact columns and an explicit sum/average to a static SVG,
data JSON and report; see [checked CSV charts](state/checked-csv-charts.md).
Scenario requests bind exact item/base/upside/downside columns to a formula-backed
XLSX, checked data and report; see
[editable scenario workbooks](state/editable-scenario-workbooks.md).
Structured extraction keeps confirmed, uncertain and missing cells explicit and
rejects every populated value that lacks a literal quote from its frozen source;
see [traceable structured extraction](state/traceable-structured-data-extraction.md).
Attributed brief requests bind every finding and action to literal evidence,
retain open questions and preserve missing owners or dates as null; see
[attributed brief and action plan](state/attributed-brief-action-plan.md).
Explicit Word template requests bind a selected DOCX to one exact set of
`{{field_key}}` values; blanks remain visible in the result instead of being
silently removed. See [DOCX template filling](state/explicit-docx-template-filling.md).
Translation and style-rewrite requests keep every exact source segment paired
with its result, preserve detected stable facts and owner-selected terms, and
publish the source hash beside a human-review comparison. See
[source-pinned document rewrite](state/source-pinned-document-rewrite.md).
An armed trigger is explicit time- and count-bounded delegation for its frozen
recipe while the Host is awake.
It watches a source condition; it does not import an entire folder automatically.
See [eleven capabilities](state/eleven-product-capabilities.md) for engine and format limits.
Reusable rosters belong to Projects. Real agents exchange
attributed messages within the same Project and receive checked upstream files.
Closed agents do not automatically wake when sent a message. Single task remains
available for direct work. See [crew state](state/project-crew-orchestration.md).
Follow-ups can copy selected prior outputs; a side panel previews/exports actual
files. It offers forty inspectable recipes and eight bundled workflow guides.
Every exact Output Studio read now states the selected hash-matched version,
the strongest format evidence that was actually inspected and the human review
still required. Reopened text, Office structure, image bytes and media metadata
remain distinct from claims about content accuracy, layout, visual fidelity or
full playback. See [artifact verification](state/artifact-verification-summary.md).
When a preserved parent version is present, the owner can explicitly load it
and compare bounded text or Office structure beside the selected current
version. The comparison restores the current exact preview and does not merge,
accept, revise or claim semantic/layout quality. See
[revision comparison](state/exact-revision-comparison.md).
The owner can also record **reviewed** or **needs changes** for the exact
Project/work/path/hash tuple. That durable human decision never becomes an
automatic quality claim and a new version starts unreviewed. See
[artifact owner review](state/exact-artifact-owner-review.md).
An optional local note makes that exact decision actionable without entering the
delivery ZIP or following a later hash. See
[owner review notes](state/exact-owner-review-notes.md).
Package selection carries the same exact-version decision forward: review
coverage and risks remain visible, and the exported schema2 manifest records the
status beside each checked hash without blocking a deliberate delivery. See
[review-aware delivery](state/review-aware-delivery.md).
Ordinary coding tasks, teams and their
Quick start guide keep Git worktrees. Recipes do not establish installed tools
or verified output quality. The owner selected one broad general-purpose ability
release, including presentations, video editing and research, under
[ADR 0039](decisions/0039-broad-general-purpose-ability-release.md). Evaluate
compatible existing skills and tools across documents, images, audio, data,
web and connected actions. Resource ingestion, tool integration and the full
ability paths still need bounded implementation and output verification.
See [conversation state](state/connected-project-conversation.md). Current internal
workspace/schema identifiers retain their meaning.

The native ability catalog exposes each recipe's declared local-tool,
optional-tool and separately checked access profile before selection. It reads
actual Project Studio readiness and routes missing setup to existing surfaces;
it never installs, prepares or starts work. “Local checks ready” is intentionally
narrow and does not prove provider entitlement, live-model quality or a useful
result. The same evidence now survives into Chat, Create, Crew and Tasks: missing
required local setup disables the native Start action and offers the exact setup
route, while optional tools and separately checked access do not become invented
blockers. See [ability readiness](state/ability-readiness-matrix.md) and
[start preflight](state/start-readiness-preflight.md).

The desktop's **System check** gives the owner one read-only view of the active
local engine, supported agent connections, production tools, image engine and
configured Project apps. It refreshes the existing bounded diagnostics in order
and links gaps to the existing setup surfaces. A completed check still does not
claim live model access, quota, tool permission or output quality. See
[owner-visible system check](state/owner-system-check.md).

The owner accepted the broad plan as the
[1.0.0 release baseline](decisions/0040-version-one-release-baseline.md): eight
capability areas, forty abilities and ten composed workflows. The
[master release plan](plans/0039-version-one-release.md) defines observable
acceptance; [release state](state/version-one-release.md) distinguishes planned
scope from verified implementation. This does not change the current version.

## Jobs to be done

Across supported workflows, a customer needs to:

- describe a goal, relevant context and what a useful result looks like;
- inspect a proposed plan and the access required before work starts;
- review and use the result rather than only monitor agent activity;
- know what is running, waiting, failed, or finished;
- understand which provider, project, and work item owns each run;
- enqueue or revise work in the project rather than repeating its context;
- answer a blocking question and cancel unsafe or stale work;
- recover useful state after the UI or host restarts;
- check status and issue safe commands while away from the machine;
- keep source, credentials, prompts, and model subscriptions under local
  control.

## Product shape

### Provider connection and default experience

Mox works through an owner-connected local Codex, Gemini CLI or Claude Code
installation; one is sufficient. Provider installation, authentication and
task/tool readiness are separate onboarding checks. Moxcrew Cloud sign-in is
optional and does not connect those providers. The local application does not
imply on-device inference or bundled provider usage. Codex app-server and
supported Claude/Gemini headless adapters provide selected-provider execution;
live account/model access remains separately unverified. See
[provider execution state](state/provider-execution.md) and
[conversation-first state](state/conversation-first-orchestration.md).
The default connection choice uses existing readiness diagnostics rather than
asking the owner which engine fits the task. The real planner infers abilities
and crew members from the goal. See [automatic connection state](state/automatic-planning-provider.md).

The default skills must produce and revise checked outputs across the approved
release scope, with tool/access preflight and attributable inputs. A recipe
alone is not a delivered skill. Expressive Mox/crew motion should clarify real
connection, work and delivery states, with reduced motion and sparse idle
rendering. [ADR0042](decisions/0042-owner-providers-default-skills-and-motion.md)
records these owner requirements. [Task0041](plans/0041-connected-project-conversation.md)
implements the conversation, safe file follow-ups, explicit bounded connection
diagnostics and saved reduced motion. Bundled guides attach to real jobs; tool
availability and complete verified output paths remain release work.

Moxcrew has two products with a hard trust boundary:

### Moxcrew

The public native Rust/egui desktop application. It detects providers, normalizes their observable
state, stores canonical local events, presents the local console, and applies
validated commands. It works offline from Moxcrew Cloud.

### Moxcrew Cloud

The optional private SaaS. It authenticates users, stores sanitized operational
projections, and delivers allowlisted command intents to paired local hosts. In
the V1 contract the only remote intent is `cancel_run`. Cloud is never the
execution authority.

### Agent packs and teams

General-purpose Project crews retain the reusable roster separately from each
mission's goal, task attempts, outputs and messages. Teams is a primary native
navigation item, with the active crew also accessible from Chat.

Ready agent packs are inspectable local data, not executable plugins. In the
legacy coding implementation an owner selects a registered Git folder, an
orchestrator, roles, and limits. The local scheduler
coordinates bounded provider runs and keeps task ownership, decisions, retries,
questions, and receipts durable. Cloud receives only the sanitized operational
projection and allowlisted expiring intents.

## Product and subscription boundary

Local is free and works without an account or subscription. Local projects,
agent teams and the planned local decision/search/ADR capabilities remain in
that free product. Users supply their own coding-provider access and pay any
provider costs independently.

Cloud is an optional subscription service for hosted and cross-device value:
remote supervision, notifications, sync and explicitly shared project memory
as each capability is implemented.
Cancellation never disables Local or removes downloaded local data. See
[ADR 0029](decisions/0029-free-local-and-subscription-cloud.md).

## Project memory

The project/source foundation gives a project a stable identity across worktrees.
Owners explicitly link registered workspaces, enter project messages, and inspect
locally captured task instructions, team goals, owner answers and approval notes.
Message edits retain revision history; changing a worktree link does not move old
sources into another project. Keyword filtering and bounded native pages keep
reads scoped. Sources remain context; owners create sourced ADR drafts separately.

The Decisions view supports proposed, accepted, rejected and superseded ADRs.
Only explicit owner acceptance makes a decision authoritative. Accepted text
and source versions are immutable; replacing a decision preserves its history.
This free Local feature requires no account, inference or embedding service.
Owned Codex work and team roles now read current accepted Local decisions through
three scoped read-only MCP tools. Worktree links share one project memory; the
agent cannot select another project or read raw source bodies. Local keyword
retrieval stays free; Cloud vector retrieval retains its paid boundary. Automatic
source-backed ADR drafts are optional per project with explicit provider-upload/usage consent; they remain proposed until owner acceptance. Existing sources require deliberate queueing. Agent Cloud attachment remains a later slice. See
[Task 0022](plans/0022-project-memory-and-decision-service.md). External agent
conversations require an explicit import; this foundation does not import them.
Memory does not widen the default Cloud data boundary. The implemented optional
subscription sharing service requires explicit project creation/linkage and
per-ADR preview and confirmation under [Memory protocol1](memory-protocol.md).
One paired installation publishes accepted decisions; explicitly linked readers
in the same personal workspace download immutable exact versions. Downloaded
copies do not become Local accepted decisions. Payment and ordinary pairing
alone do not upload memory. Access loss keeps downloaded copies visibly stale;
sharing off stops further access, without erasing copies already downloaded.

## V0 promise

The following is the implemented coding-control milestone and its release
evidence contract. It is not the limit of the general-purpose product direction
or proof that non-coding execution already works.

V0 is complete when one user can:

1. install Moxcrew locally;
2. see Claude Code, Codex, and Gemini CLI availability and active work in one
   normalized view;
3. create a local work item and send it through a supported provider;
4. observe durable lifecycle history and recover after restart;
5. pair the installation with Moxcrew Cloud through an outbound connection;
6. view sanitized status remotely;
7. issue the safe V1 remote cancel action and receive a definitive receipt.

macOS is the development reference platform. Native Windows and Linux build
and runtime evidence are desktop release gates. The CI matrix includes macOS
ARM64/Intel, Windows x64, and Linux x64/ARM64 targets.

## Explicit non-goals for V0

- reselling model tokens or subscriptions;
- a general-purpose workflow engine;
- unbounded autonomous planning or permanent background agents;
- cloud execution or hosted coding sandboxes;
- arbitrary shell access from a browser;
- uploading repositories, diffs, raw prompts, transcripts, or terminal output;
- mobile-native applications;
- organization SSO, enterprise policy, or self-hosted Cloud;
- plugin marketplaces or a generic provider SDK.

## Product principles

- Local-first is a trust promise, not a cache strategy.
- Show operational truth before adding automation.
- Safe remote control beats broad remote control.
- A provider abstraction must preserve useful differences, not hide them.
- Cloud value must not make the local application intentionally incomplete.
- The smallest complete control loop is more valuable than a broad mockup.

## Success criteria

Before a public V0 launch:

- all three providers pass the same observation and lifecycle conformance suite;
- a local restart does not lose acknowledged work or terminal run state;
- remote commands are idempotent and always end in applied, rejected, expired,
  or failed;
- redaction tests prove forbidden data is absent from default Cloud payloads;
- a new user reaches the first unified agent view in under ten minutes;
- the local application remains fully usable when Cloud is unavailable;
- macOS and Windows installation paths are documented and tested.
