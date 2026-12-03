# Release design — automatic version bump and GitHub release on merge to `main`

Status: agreed 2026-12-01. Approach **A**: a push to `main` bumps, tags, builds and
publishes in one workflow, and a `v*` tag push is the only re-publish path.

## Intent

Every merge from `devel` into `main` is a release of three binaries (`ferrite`,
`FerritePLC` and, on Windows, `FerritePLC-Installer`) for Windows x64 and Linux
x64. The workflow derives the next version
from conventional commits, commits the bump, tags it, builds, and publishes a GitHub
Release — no human step unless someone wants to override the number or hold a merge
back.

## Goals

- A `devel` → `main` push ends with: version bumped on `main`, a `vX.Y.Z` tag on that
  bump commit, and a GitHub Release carrying both zips.
- The bump is derived automatically from commit types since the last semver tag
  reachable from the release commit.
- Humans can override (`release:vX.Y.Z`, `release:minor`) or hold (`[skip release]`).
- A failed build never re-bumps: re-publishing is a separate, tag-triggered workflow.
- The workflow never releases from a non-`main` branch and never loops on its own
  bump commit.

## Non-goals

- crates.io publishing (distribution is binaries; see Also-fixed).
- Release PRs or release branches (approach C) and split bump/publish workflows
  (approach B).
- Signed artifacts, SBOMs, provenance, hosted docs.
- Changelog files. `RELEASE_NOTES.md` stays hand-written and is **not** touched by CI,
  including its "Commit:" line.

## Anti-goals

- Shipping binaries built from a commit that does not carry the tag's version.
- Silently skipping a release because a ref is missing or a command's exit code was
  misread.
- Two different version numbers derived by two mechanisms.

## Constraints (confirmed against this repo)

- All 14 member crates use `version.workspace = true`; the only literal is
  `Cargo.toml:26`. Editing it propagates at manifest read — no per-crate edit.
- `.cargo/config.toml` sets `PKG_CONFIG` to a **Windows** shim and a musl linker config
  unconditionally, so the Linux CI job overrides it with `/usr/bin/pkg-config`.
- `default-members` lists `ferrite-cli`, `ferrite-gui` and `ferrite-installer`, so a
  bare `cargo build --release` produces every shippable binary; Cargo does not order
  them, so the release build still selects packages explicitly and links the
  installer last (`-p ferrite-cli -p ferrite-gui`, then `-p ferrite-installer`).
- `[profile.release]` has no `strip`; `RELEASE_NOTES.md` promises stripped binaries, so
  CI strips after building rather than changing the local profile.

## Trigger and guards

Two workflows:

| Workflow | Trigger | Role |
| --- | --- | --- |
| `release.yml` | `push: branches: [main]` | bump → tag → push → build → publish |
| `release-republish.yml` | `workflow_dispatch(tag)` | build → publish for an existing tag; never bumps |

`metadata` job of `release.yml` fails the run (does not silently skip) unless:

1. `git rev-parse --verify origin/devel` succeeds — fetch `devel` explicitly with
   `git fetch origin devel`, `fetch-depth: 0`.
2. `origin/devel` is an ancestor of the pushed tip
 (`git merge-base --is-ancestor origin/devel HEAD`): every commit on `main` has
 already gone through `devel`, whether the merge was a fast-forward or a real
 merge commit. The opposite direction (`HEAD` an ancestor of `origin/devel`) is
 *not* usable: a GitHub merge commit exists only on `main`, so it is never an
 ancestor of `devel`, and that check would reject every normal merge.

If the ancestry check fails, the run stops with a message recommending
`[skip release]` or a `release:` footer, for a hotfix pushed straight to `main`.

**Skip logic lives in exactly one place** (the helper, see Version derivation):
`[skip release]` in the pushed commit's subject (or on a line of its own) yields
`bump = none`, and the
`release` job is gated on `needs.metadata.outputs.bump != 'none'`. The bump commit
carries `chore(release): vX.Y.Z [skip release]`, so the run it triggers derives
`none` and stops. There is no separate "is this our commit" check.

## Version derivation (implemented once, in a helper)

Helper: `tools/next-version/` — a tiny Rust crate **outside** the Cargo workspace (its
own `[workspace]` table, not a member), built with `cargo build --manifest-path
tools/next-version/Cargo.toml --release`. It has no dependencies, so it does not
perturb `Cargo.lock` and cannot be confused with the version it is about to write.

Input: `--from-ref <ref>` (default `HEAD`). Output: one JSON line
`{"bump":"minor|patch|major|none","version":"0.2.0","tag":"v0.2.0"}`.

Derivation order:

1. **Skip:** the pushed commit's subject ends with `[skip release]`, or one line is
 exactly that marker → `none`. Prose elsewhere in the body is ignored, so a commit
 that merely documents the marker does not hold the release.
2. **Baseline:** highest semver tag reachable from `<ref>`, using
   `git tag --merged <ref>` + parsing (never `git describe`, which exits 128 when no
   tag is reachable — treated as "no tags"). Non-semver tags such as `v0.1` normalise
   to `0.1.0`; unparseable tags are ignored. No reachable tag → base `0.0.0`.
   *Expected state for the first run:* after the first `devel` → `main` merge, `v0.1`'s
   commit becomes an ancestor of `main`, so the baseline is `0.1.0` and the first
   automatic release is `0.2.0`. Fixtures encode both the "no tag reachable" (`0.1.0`)
   and "v0.1 reachable" (`0.2.0`) cases.
3. **Override:** `release:vX.Y.Z` footer → that version exactly; `release:minor|major|
 patch` footer → that bump kind over the baseline. Explicit bump kinds are taken
 literally (a `release:minor` past 1.0 stays a minor); an explicit version is
 floored at baseline + patch, so a stale or mistyped number still produces a tag.
4. **Automatic:** any `feat` or breaking marker (`!` / `BREAKING CHANGE:`) → minor
   while major is 0, else major; otherwise (fix/perf, or no conventional commits) →
   patch. Every release path ships binaries, so `none` only comes from rule 1.

Unit tests are table-driven over fixed commit/tag fixtures. The binary itself is
exercised against a scratch git repo (no tag → `0.1.0`, `v0.1` → `0.2.0`, a tag
on `HEAD` → `none`, `release:major`, `[skip release]` on a merge) and against this
repository's real history before the workflow is trusted.

## Release job (`release.yml`)

Final shape: **`metadata` → `bump` → `build` (reusable matrix) → `publish`**.
Only `bump` writes to the repository; `build` checks out the tag that `bump` created,
so a binary can never come from a commit without the tag's version.

`bump` (`needs: metadata`, `if: needs.metadata.outputs.bump != 'none'`):

1. Checkout `main`, `fetch-depth: 0`, `fetch-tags: true`, credentials =
`secrets.RELEASE_TOKEN || secrets.GITHUB_TOKEN`.
2. Build the helper, run it on `HEAD`, export `version` / `tag`.
3. The helper's `--write` mode rewrites only `[workspace.package] version` in
`Cargo.toml` (comment-preserving, single line). Then
`cargo metadata --format-version 1 > /dev/null` refreshes `Cargo.lock` — the one
deterministic lock refresh (no `cargo update`).
4. `git commit -am "chore(release): vX.Y.Z [skip release]"`, then
   `git push origin HEAD:main` (three attempts, 5s/10s/15s backoff).
5. The tag is created **through the API**, not with `git push refs/tags/...`:

   ```bash
   gh api --method POST repos/$GITHUB_REPOSITORY/git/tags \
     -f tag="$TAG" -f message="FerritePLC $VERSION" -f object="$SHA" -f type=commit
   gh api --method POST repos/$GITHUB_REPOSITORY/git/refs \
     -f ref="refs/tags/$TAG" -f sha="$TAG_OBJECT"
   ```

   The first live run had the remote reject the tag with no reason at all
   (`! [remote rejected] v0.2.0 -> v0.2.0 (failed)`) *after* the branch push had
   already succeeded, which left a version bump on `main` with no tag and no
   release. Creating the ref server-side avoids the receive-pack path that refused
   it, returns a real error if it fails, and is idempotent: an existing tag on the
   same commit is accepted, an existing tag on another commit fails the run.

The tag is created on the bump commit, so the commit that triggered the run is not
the one carrying the version.

`build` (`needs: bump`, `uses: ./.github/workflows/release-build.yml`):

- One matrix entry per platform, both checking out `ref: needs.bump.outputs.tag`.
- Both platforms run `cargo build --release -p ferrite-cli -p ferrite-gui`; Linux
  apt-installs `pkg-config libudev-dev libx11-dev libxcursor-dev libxrandr-dev
  libxi-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev wayland-protocols
  libfontconfig-dev libfreetype-dev libegl-dev libgl-dev` and sets
  `PKG_CONFIG=/usr/bin/pkg-config` (overriding the shim path from
  `.cargo/config.toml` with the real pkg-config; clearing it to an empty string is
  harder to reason about).
- Windows then builds `-p ferrite-installer` in a **second step**: the installer
  embeds `target/release/FerritePLC.exe` with `include_bytes!`, so the application
  must exist before the installer is linked.
- Strip the binaries (`strip` on Linux, `llvm-strip` from the Rust toolchain's
  `llvm-tools-preview` component on Windows), then zip per platform:
  `ferrite-vX.Y.Z-windows-x64.zip` (`ferrite.exe`, `FerritePLC.exe`,
  `FerritePLC-Installer.exe`), `ferrite-vX.Y.Z-linux-x64.zip` (`ferrite`,
  `FerritePLC`), uploaded as artifacts.

`publish` (`needs: [bump, build]`) checks out the repository (needed by
`--generate-notes`, which reads the previous tags from the local clone), downloads
both artifacts and runs
`gh release create "$TAG" --repo "$GITHUB_REPOSITORY" --verify-tag --generate-notes`
`dist/*.zip`. Without the checkout the first release of `v0.3.0` failed with
`fatal: not a git repository`.

The build lives in `release-build.yml` (`on: workflow_call`) so the artifact names,
dependency list and strip/zip rules exist once and the re-publish workflow cannot
drift from the release workflow.

## Re-publish (`release-republish.yml`)

`workflow_dispatch` with a required `tag` input. It calls the same `build` workflow
with that tag, then uploads the assets into the existing Release
(`gh release view` → `gh release upload --clobber`, or `gh release create` when the
Release is missing). No bump, no commit, no new tag. This is the only re-run path.

A `push: tags: ['v*']` trigger was considered and dropped: `release.yml` pushes the
tag itself, so every normal release would start a second full build racing the first
to create the same Release. Manual dispatch is the whole human path.

## Windows installer artifact

`crates/ferrite-installer` produces `FerritePLC-Installer.exe`, a console program that
installs `FerritePLC.exe` into `C:\Program Files\FerritePLC`, sets the system
`FERRITEPLC_HOME` variable, appends that directory to the system `Path` (skipped when
already present, case-insensitive, `;`-separated) and drops `FerritePLC.lnk` on the
public desktop.

- **Elevation:** both executables request administrator rights. `build.rs` passes
  `/MANIFESTUAC:level='requireAdministrator'` plus `/MANIFESTINPUT:<crate>/installer.manifest`
  (or `ferrite.manifest` for the application), so Windows prompts for UAC as soon as
  either program starts. The link arguments are scoped to the binary target
  (`test = false` on each `[[bin]]`), which keeps `cargo test` runnable without an
  elevation prompt. An explicit `ferrite.manifest` file is used rather than relying on
  link.exe's built-in snippet, so the same manifest works on every toolchain.
- **Payload:** `build.rs` copies `target/<profile>/FerritePLC.exe` into `OUT_DIR` and
  the binary embeds it with `include_bytes!`. Cargo does not order two independent
  binaries, so `scripts/build-release.ps1` builds the application first and the CI
  release job does the same in a second step. When the file is missing the build
  embeds a placeholder and the installer falls back to the `FerritePLC.exe` next to
  itself at run time.
- **Application:** `FerritePLC.exe` embeds `crates/ferrite-gui/ferrite.manifest`, which
  requests `requireAdministrator` with no `asInvoker` fallback: Windows shows a UAC
  prompt on every manual start (verified on the linked binary: `requireAdministrator`
  present, `asInvoker` absent). The manifest is linker input for the binary only, so
  `cargo test -p ferrite-gui` still runs the library tests unelevated. Expect the OS
  elevation prompt when running the binary from a terminal; a non-elevated launcher
  fails with `error 740` instead of starting.

## Also fixed as part of this change

- Every member crate's `[package]` gains `publish = false` (`publish` is not
inherited from `[workspace.package]` here), so an accidental `cargo publish` cannot
ship half the workspace.
- The design doc itself lives under `docs/release-workflow.md` (tracked), not under the
  git-ignored `docs/superpowers/`.

## Decisions (approaches considered; A picked)

- **A. One push-to-`main` workflow that bumps, tags and publishes (chosen).** One
  identity for "number chosen" and "artifacts published".
- **B. Split bump and release workflows on `main`** — rejected: two writers, and the
  release half would trust a tag anyone can push. (The chosen shape's `v*` workflow is
  *not* this: it only rebuilds an existing tag and never derives a number.)
- **C. Release PR flow** — rejected: contradicts "one release per `devel` → `main`
  merge".

## Open items for the maintainer (non-blocking, defaults chosen)

- Branch protection on `main` may reject the bot push; default is to read
  `RELEASE_TOKEN` first so adding the secret is the whole fix.
- `RELEASE_NOTES.md` download table stays hand-maintained and may drift.