# Native desktop release

The 0.13 source builds a standalone Rust/egui desktop. Installers use
cargo-packager 0.11.8. Node, Tauri, WebView2 and WebKit are not runtime or desktop
build requirements. npm publication is retired. Pushing a reviewed version tag,
public signing and Cloud deployment remain explicit owner release actions.

The 0.13.3 Public Preview targets Windows x64, macOS ARM64/Intel and Linux
x64/ARM64. Its tag-gated workflow created an unsigned GitHub pre-release after
all five native jobs passed. The
[previous release](https://github.com/BaydoganMirac/moxcrew/releases/tag/v0.13.1)
contains the original six macOS and Linux installers.

The [0.13.4 Public Preview](https://github.com/BaydoganMirac/moxcrew/releases/tag/v0.13.4)
publishes the verified Linux x64 Deb and AppImage. Its release notes link to the
commit-pinned installers and their checksums.

The [0.13.5 Public Preview](https://github.com/BaydoganMirac/moxcrew/releases/tag/v0.13.5)
adds GitHub repository import for Linux x64. Its Deb and AppImage passed native
launch and exit checks. The release notes link to the verified installers and
checksums. Windows, macOS and Linux ARM64 installers are available from 0.13.3.

The owner-approved [1.0.0 master plan](plans/0039-version-one-release.md) is the
next broad release target. Its [state](state/version-one-release.md) and ability
acceptance matrix add output/integration requirements to this release procedure.
The target alone does not bump package versions or establish release readiness.

## Verify a reviewed version

1. Run Rust workspace tests, Clippy and formatting checks.
2. Build the standalone release binary and package it through `Packager.toml`.
3. Verify an actual native frame, host-open errors, forms, normal close,
   provider loss/cancel and offline-copy migration on each advertised OS.
4. Inspect the native CI macOS ARM64/Intel, Windows x64 and Linux x64/ARM64
   artifacts. A configured matrix does not establish native success.
5. Measure startup, idle process memory/CPU and active-work behavior. Provider
   process costs and canonical history size must be distinguished from UI cost.
6. Test allowlist redaction and consented staging Cloud pairing. Keep package
   checksums and a pre-upgrade backup; do not claim an ad hoc development
   signature as a public signed release.

## Packaging

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo build --locked --release -p moxcrew-desktop
cargo packager --config Packager.toml --formats app,dmg
```

Local output is `dist/native`. On Linux use `--formats deb,appimage`. For
Windows x64, build with the static Visual C++ runtime and stage the executable
in the configured binaries directory using PowerShell.

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --locked --release -p moxcrew-desktop --target x86_64-pc-windows-msvc
New-Item -ItemType Directory -Force target/release | Out-Null
Copy-Item -LiteralPath target/x86_64-pc-windows-msvc/release/moxcrew-desktop.exe -Destination target/release/
cargo packager --config Packager.toml --target x86_64-pc-windows-msvc --formats nsis,wix
```

The Windows runner checks the binary's imported runtime libraries, installs the
NSIS package in a disposable location and extracts the MSI. It compares both
payloads with the SHA-256 of the release build.

Only an exact `v0.MINOR.PATCH` tag matching both the workspace and packager
versions enables publication. The manifest covers one Windows EXE, one Windows
MSI, two macOS DMGs, and an AppImage and Deb for each Linux architecture.
The publisher checks the exact filenames, rejects empty or unexpected files
and verifies the checksum manifest before creating the GitHub pre-release.

The native folder picker is pinned to RFD 0.17.2: AppKit on macOS, Shell on
Windows, and XDG portal/Zenity fallback on Linux. Verify the macOS bundle's
folder-access purpose keys from `assets/macos-permissions.plist`. Native Linux
checks must exercise a distribution-provided portal backend or Zenity, with
`libdbus-1-3` available; no GTK/WebView runtime is bundled. macOS access denial
must not be worked around by silently changing ACLs or requesting Full Disk
Access.

macOS public distribution requires Developer ID signing/notarization; Windows
publisher signing needs owner credentials. Keep credentials outside source and
model context.

The optional native account flow requires a compatible Cloud deployment with
Desktop account protocol1. Configure the real HTTPS origin and
the provider's fixed browser callback, then verify signed-out browser continuation,
allow/deny, native return, restart/account refresh and self sign-out on each
advertised OS. Synthetic local proof does not establish live OAuth/email or TLS.
Local must remain usable without an account or reachable Cloud.

## Interface 0.12

Task0036 refreshes presentation, bundled fonts and platform icons without new
canonical events, services or production dependencies. That interface-only
baseline preserves 0.11 readability. Subsequent Task0040 development changes
write V8 Create/retry/export audit facts; a pre-Task0040 reader cannot read those
facts even though the source version remains 0.12.0. Existing V6/V7 and the V8
backup/rollback requirements below apply. See [interface state](state/product-studio-interface.md)
and [Create state](state/project-create-studio.md). Task0041 adds V9 chat/motion
audit and schema2 desktop preferences (schema1 remains readable). Verify durable
history, selected-input hash/original preservation, exact receipt scope, all
connection failure states and reduced-motion/idle repaint behavior. Preserve a
stopped pre-upgrade backup before the first V9 command; older development
builds cannot read the new log. See [conversation state](state/connected-project-conversation.md).

## Native rendering proof

Test-only `ui-smoke` builds support eframe's screenshot capture and timed normal
close in an explicitly empty test directory. Set `MOXCREW_NATIVE_SMOKE=1` to
prevent provider probing. These controls are absent from production builds.
The UI tests also paint all tabs without a display and exercise action payloads.
The `decisions` scene creates real disposable source/ADR events with proposed,
accepted, rejected and superseded states and opens an exact decision read.
The `projects`, `folder-picker` and `folder-error` test scenes create an isolated
Git fixture. The error scene removes write permission only from that fixture;
restore its mode during test cleanup. `MOXCREW_SMOKE_MIN_WINDOW=1` checks the
800×560 layout, and `MOXCREW_SMOKE_LANGUAGE=en` selects English. Check actual
native dialog opening, neutral cancellation and normal close with the sheet
open. These scene controls are also absent from production.
For a modal, use `MOXCREW_SMOKE_SCREENSHOT_TO=/absolute/test-image.png` rather
than eframe's early two-pass screenshot: it waits for sizing frames, requests
the rendered image, saves it and closes through Host shutdown. Its PNG writer
is an optional test-only dependency already used by eframe, not a new production
runtime component.

The screenshot feature reads the OpenGL framebuffer; it alone does not prove
that macOS presented the shipped window. Also launch the production App through
LaunchServices with an explicit disposable `MOXCREW_DATA_DIR`, then inspect
an OS capture of only that test process's window. Close all older Patchfleet
instances first: the shared bundle identifier can route an Applications launch
to an already-running 0.3 WebView copy. Record the actual launched PID/bundle,
version and executable hash. Keep provider probes disabled or bound to failing
test executables, and terminate only the test instances.

When a developer already has an older Patchfleet DMG mounted, the packager's
create-dmg helper may collide with its volume name. Preserve that owner mount.
Package the App first, then use hdiutil with a distinct versioned volume name
and a temporary folder containing the App, Applications shortcut and LICENSE.
Verify the resulting compressed image before handing it off.

Current packages use `com.moxcrew.desktop`, `moxcrew-desktop` and the Moxcrew
canonical data paths. The packaged App is `Moxcrew.app`; CI archive and
verification paths use that name. Theme smoke controls accept
`MOXCREW_SMOKE_THEME=light` or `dark`; these remain test-only.

The `create-catalog` and `create-results` scenes seed a disposable non-Git
Project and queued job. The results scene writes deterministic Markdown/CSV
fixtures to its real outputs directory and reads them through the Host. Neither
scene runs a model or renderer; filenames/content explicitly identify fixtures.

The `chat-compose`, `chat-history`, `chat-results`, `chat-connections`,
`chat-reduced` and `chat-empty` scenes exercise the conversation using fresh
disposable canonical Project/job data. History and output reads go through the
Host. The connection scene injects explicitly fixture-only provider DTOs; no
installed CLI is probed. These images establish native rendering and containment,
not a model result, provider sign-in or verified ability output.

Windows installer templates are pinned to cargo-packager0.11.8 under
`crates/moxcrew-desktop/assets/windows/`. New NSIS installs use Moxcrew registry,
install and shortcut directory identities; exact Patchfleet keys are read only
to remove a recognized prior installation. Reconcile the documented delta when
upgrading the packager. Before a Windows release, exercise actual fresh install,
upgrade from Patchfleet (including custom directories), cross-format upgrade
and uninstall/data preservation. Source/template checks do not replace that gate.

## Rollback

Close the app and restore a compatible executable and verified data backup.
Native 0.4 keeps the 0.3 Rust data layout; no migration is required between them.
Native 0.5 reads that existing state and adds V3 project/source facts only when
new owner memory commands or bound work occur. The 0.3/0.4 readers cannot read
V3 events; rollback restores the stopped, unchanged pre-upgrade backup.
Native 0.6 additionally reads/writes V4 local decision commands and facts.
Creating or transitioning an ADR requires a 0.6 reader thereafter; a 0.5
rollback uses the unchanged pre-upgrade data copy. Merely opening an existing
valid log does not fabricate an ADR or upload its contents.
Native 0.7 additionally reads/writes V5 shared-memory queue, attempt and receipt
facts. Back up the closed data directory before the first shared-memory action;
rollback to 0.6 after a V5 write uses that unchanged pre-upgrade copy. Verify the
separate Memory protocol1 service before enabling publication in a deployment.
The `shared-reader` and `shared-publisher` UI smoke scenes require a disposable
loopback memory service and fresh fixture pairing codes; the private two-Host
integration driver supplies these. They never use an installed app or owner data.
The historical Node 0.2 reader cannot read local V2 audit events: restore its
unchanged pre-migration data when rolling back to Node. Never run two writers.

See [installation](install.md), [ADR 0024](decisions/0024-native-rust-desktop-ui.md)
and [current evidence](state/native-rust-desktop.md).

Native 0.10 writes V6 run-bound memory context facts only when preparing a
project-bound agent launch. Readers before 0.10 reject those facts. Preserve the
stopped pre-upgrade backup for rollback. Verify MCP inventory plus actual context
preflight against an isolated Codex 0.155.1+ without a model turn. Check two
worktrees, terminal revocation, stale context, and no source/query/token export.

Native0.11 adds V7 extraction settings/jobs/provenance when the owner uses the
new commands. Preserve the stopped pre-upgrade backup before enabling or
queueing; older readers reject V7. The extraction-memory and extraction-decisions
smoke scenes use deterministic canonical provider results without any live model
turn. Verify consent/default-off, source edit/disable cancellation and truthful
manual retry in addition to the existing Local acceptance lifecycle. See
[draft evidence](state/automatic-drafts.md).

Task0040 adds V8 owner-command audit events for project job enqueue, result
export and work retry (including ordinary retries). Close and back up the data
directory before the first such command. Readers without V8 support reject
those events. Rollback restores the complete unchanged pre-upgrade data copy;
never delete or rewrite V8 lines to make an old reader open the directory.

Task0052 adds V14 Project capability facts. Preserve a complete stopped backup
before first capability mutation. Rollback to an earlier development build restores
that unchanged copy; never remove V14 events or partial mission allocations.
Verify exact Project/hash input batches, accepted-only skill context, literal
evidence, trigger pause/expiry/re-arm recovery and applied allocation receipts.
Engine protocol peers establish integration only. Native macOS media/browser
proof and separate live-model/Windows/Linux gates are recorded in
[capability state](state/eleven-product-capabilities.md).
Create does not bump the current development source to 1.0.0.

Task0067 adds V15 exact artifact owner-review facts. Preserve a complete stopped
backup before the first review mutation. Earlier readers reject V15; rollback
restores the unchanged pre-upgrade copy. Never remove review events to make an
older build open the current data directory.

Task0069 adds V16 bounded owner-review notes while retaining V15 replay. Preserve
a complete stopped backup before the first noted review mutation. Earlier readers
reject V16; rollback restores the unchanged pre-upgrade copy. Never strip notes
or rewrite V16 facts to make an older build open the directory.

Task0103 adds V17 adaptive checkpoint evaluation facts. Preserve a complete
stopped backup before the first adaptive mission. Readers before 0.13 reject V17;
rollback restores the unchanged pre-upgrade copy. Never strip evaluations or
rewrite V17 facts to make an older build open the current data directory.
ADR0057 keeps those facts replayable and moves stricter checkpoint integrity to
V18. Preserve a complete stopped backup before the first V18 checkpoint; readers
without V18 support reject it. Never rewrite V18 facts as V17 for rollback.
Task0104 adds V19 reviewer allocations and V20 recovery checkpoints for terminal
adaptive failures. Preserve the same complete stopped backup before recovery;
rollback must restore it instead of rewriting V19/V20 facts.

Version 0.13.3 also records a direct chat answer in a V21 planner completion.
Check rollback with the complete stopped backup from before the upgrade.

Task0041 adds V9 owner audit for project_chat_send and desktop_motion. Rollback
uses the complete stopped pre-upgrade copy, including preferences. Never remove
new audit lines or downgrade the preferences file in place.
