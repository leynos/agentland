# Developer's guide

This guide is an internal reference for maintaining the current Agentland
placeholder runtime and its documentation-adjacent asset workflow.

## Spelling policy

Run the spelling gate with:

```bash
make spelling
```

`TYPOS_CONFIG_BUILDER_VERSION` in the `Makefile` pins the
`typos-config-builder` release the gate runs (currently `v0.1.3`). Raise it
together with the regenerated `typos.toml`, never on its own.

The tracked `typos.toml` is regenerated on every run from the live shared
en-GB-oxendict dictionary and the repository-specific `typos.local.toml`
overlay. Never edit generated entries by hand; add only narrow repository
terminology to the overlay. Because the dictionary is live, `typos.toml` must
never be drift checked in continuous integration.

The shared config builder refreshes the dictionary into an untracked local
cache only when the authoritative copy is newer. A valid cache remains usable
when the network is unavailable.

## Coverage publication

Coverage has two workflows, and the split is a contract (concordat's CV-005,
`main-owned-codescene-coverage`), not a convention.

- `ci.yml` measures Cobertura coverage on every pull request with the shared
  `generate-coverage` action, `with-ratchet: 'true'` and
  `publish-artefact: 'false'`. A drop against the ratchet baseline fails the
  pull request. The lane holds no CodeScene credential, has no upload step, and
  never contacts CodeScene.
- `coverage-main.yml` runs on every push to `main` and on dispatch. It measures
  the same source with the same action, format, output path, and default
  baseline files. A push to `main` writes the ratchet baseline every pull
  request compares against; a dispatch reads it without advancing it. The lane
  then uploads the report to CodeScene in explicit upload mode. A check step
  reports whether the secret is set by evaluating
  `${{ secrets.CS_ACCESS_TOKEN != '' }}` into its output, and no step holds the
  token in its `env`, because the composite upload action would hand a step
  `env` to its nested `upload-artifact` and cache steps; the upload step passes
  the secret as its `access-token` input. The check runs earlier in the
  upload's own job, under no default shell, since a step's output is readable
  only there. The upload's `if:` is exactly
  `steps.codescene-token.outputs.available == 'true'` joined by `&&` to
  `github.ref == 'refs/heads/main'` (a dispatch can name any branch, and any
  further conjunct could only narrow, defeat, or invert the upload), and the
  workflow's concurrency group, exactly
  `${{ github.workflow }}-${{ github.ref }}` at every level, never cancels a
  run in progress and never overlaps two runs, so triggered runs (push and
  dispatch) upload in commit order and a burst of merges cannot abandon a
  baseline write. A manual re-run of an older `main` run is an operator action
  that republishes that commit's coverage and baseline until the next push
  supersedes it. The workflow answers exactly a push to `main` and
  `workflow_dispatch`, and the coverage selection both lanes run is pinned in
  the contract.

One known exception: a Dependabot pull request merged by the automerge workflow
with `GITHUB_TOKEN` fires no push event, so that merge is neither measured nor
uploaded until the next push to `main`; shared-actions #518 tracks the fix.
There is deliberately no `schedule` trigger to paper over it. Likewise, a
dispatch that replaces a pending push uploads the same or a newer commit, but
the ratchet baseline is saved only on a push, so it stays one commit behind
until the next push; shared-actions #518 covers that too.

The reasons are both quiet failures: a pull request from a fork cannot read the
secret, so an upload there is silently skipped, and CodeScene accepts an upload
only for a branch it analyses, which a pull request head is not.

`make test-workflow-contracts` enforces the split by running
`cv005-contracts check`, the shared contract library in `leynos/shared-actions`
(`packages/cv005-contracts`), from a full commit named by `CV005_CONTRACTS_REF`
in the Makefile; CI runs it in a "Check the CV-005 contracts" step. A fix to
the rules is therefore a pin bump. The target needs `uv`, which fetches the
Python 3.13 the library runs under. The repository's parameters are in
`.github/cv005.toml`: its `repository` name and the `[selection]` the baseline
measures, which the publisher's generator must carry and every pull-request
lane must match. The library's own suite proves each rule refuses the shape it
exists to refuse, so this repository keeps no copy of the readers or the
refusal cases.

The rule covers every workflow a pull request can reach, following local
reusable-workflow calls transitively, and every other workflow too: only the
publisher may hold the token, reach a secret by a computed name, name the
CodeScene host, run the CLI or the uploader, or touch the retired
`CODESCENE_CLI_SHA256` variable. Workflows are read strictly: a duplicate key,
or a workflow declaring both `on` and `true`, is refused rather than silently
resolved, and a reading failure exits 2 rather than passing. The pull-request
surface is seeded by every event that runs a workflow for a pull request, and a
workflow a push starts, or one it calls, may run a ratcheted coverage step only
behind `if: github.event_name == 'pull_request'`, so the publisher stays the
baseline's only writer. When adding a workflow, keep CodeScene, `cs-coverage`,
and the token out of it unless it is the publisher; the library names the
clause a change breaks.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, so the Makefile
recipes that set it compose the standard's flags onto any inherited value (CI's
`setup-rust` exports one). Two builds are deliberately excluded: coverage
assigns `RUSTFLAGS` without the fast flags, because a measurement should not
depend on them, and the release recipe and workflow keep the platform linker,
because they assign `RUSTFLAGS` (even an empty value displaces the
configuration). Cargo has no per-profile `rustflags`, so a direct
`cargo build --release` takes the configuration's flags unless `RUSTFLAGS` is
assigned too.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for the release target (the coverage exclusion is checked
in the workflow steps) on a Linux host, and the `setup-rust` steps of the CI
workflows (each must pass `install-mold`), so a flag lost through a recipe or
workflow edit fails there. The decision is recorded in
[ADR 001](adrs/adr-0001-rust-build-standard.md). The contract also holds the
Cranelift declarations the development profile needs
(`[unstable] codegen-backend = true`, the `rustc-codegen-cranelift-preview`
component and the Whitaker action's `cranelift: 'true'` input). It runs
`make -n`, so a direct `cargo test` needs GNU make on the `PATH`; it fails when
`make` is missing instead of skipping, so a missing tool cannot read as a pass.

### Development build footprint

The development profile sets `incremental = false` and `debug = 0` in
`[profile.dev]` of `.cargo/config.toml`, beside the disabled Cranelift
selection, so a dev build keeps no incremental state or debug information. To
debug, set `CARGO_PROFILE_DEV_DEBUG=true`; to rebuild incrementally, set
`CARGO_INCREMENTAL=1` (unset any `sccache` wrapper first, which refuses
incremental builds). `.cargo/config.toml` also sets
`[unstable] embed-metadata = false`, the native Cargo key for nightlies from
2026-07-31, so Cargo coordinates metadata output itself. No raw rustc metadata
flags are used, and the pin is not moved to suit the key.
`tests/build_footprint_contract.rs` holds all three settings and reads them by
parsing the repository's own configuration. It starts no Cargo process.

### Whitaker isolation

`make lint` runs Whitaker with the literal `RUSTFLAGS="-D warnings"`, from the
checkout's parent directory with an absolute `--manifest-path`. Whitaker runs
under the toolchain its installer manages, so it takes none of the development
standard (no parallel frontend, no `mold` linker flag and no inherited
`RUSTFLAGS`), and because it starts outside the checkout, Cargo never discovers
`.cargo/config.toml` and any Cranelift profile an opt-in enables there, which
that toolchain does not carry. The build-standard contract reads that isolated
command as exempt from the restatement clauses only when a `cd` out of the
checkout precedes it on the same recipe line, and ADR 001 records the exception.
`tests/whitaker_isolation_contract.rs` reads the real `make -n lint` output
and fails unless Whitaker starts from the checkout's parent, assigns the literal
`RUSTFLAGS="-D warnings"` and names the manifest by absolute path.

Whitaker also gates cognitive complexity. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with the `experimental` key in its
`[whitaker]` table; Dylint reads it from the manifest's workspace root even
though Whitaker starts outside the checkout. Fix a finding by extracting named
helpers, never by raising the threshold.

### Cranelift

LLVM is the default codegen backend: the estate standard dropped Cranelift,
with review due 14 May 2027 (see the
[concordat decision record](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md)).
The Cranelift selection in `.cargo/config.toml` is commented out; uncommenting
it is a persistent opt-in and must come with `SELECTED = true` in
`tests/build_standard_support/cranelift.rs`. For a one-off opt-in, pass
`--config 'profile.dev.codegen-backend="cranelift"'`; Cranelift does not
unwind, so no test may rely on a caught panic under it. An inherited
`CARGO_PROFILE_*_CODEGEN_BACKEND` can still select it. Coverage selects LLVM
explicitly (`CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm`), because instrumentation
needs it, and release builds use the release profile.

## Runner placement

`ci.yml`'s `build-test` and `coverage-main.yml`'s `coverage-baseline` run on
`ubicloud-standard-2`. `coverage-upload` runs on `ubuntu-latest`. `runs-on`
selects Ubicloud with the runner-selection expression:

```yaml
runs-on: >-
  ${{ (github.event.pull_request.head.repo.fork
  || github.event.pull_request.user.login == 'dependabot[bot]')
  && 'ubuntu-latest' || 'ubicloud-standard-2' }}
```

A pull request from a fork cannot obtain an Ubicloud runner, so it falls back to
`ubuntu-latest`. So does a pull request Dependabot opened: hosted minutes cost
nothing on a public repository, and Dependabot opens many pull requests. The
expression tests the pull request's author, not `github.actor`, because the
actor is whoever triggered the run, so a person pushing to a Dependabot branch
would flip the runner. A push and a dispatch have no pull request, so both
values are empty strings (falsy) and the expression selects Ubicloud. A fork's
or Dependabot's pull request therefore restores a hosted cache that main no
longer refreshes, and a Dependabot pull request builds cold; a second hosted
writer would pay double on every main push.

`coverage-baseline` sits on Ubicloud because each runner provider keeps its own
cache store, so the baseline the Ubicloud lane reads must be saved from
Ubicloud. No job on main writes the compiler cache `make lint` reads, so a pull
request's first run compiles it all and later pushes to it run warm.

An Ubicloud runner is a self-hosted just-in-time runner, so GitHub's six-hour
cap for hosted jobs does not bound it and a hung job would hold a billable
runner. Every job whose `runs-on` can select Ubicloud therefore states its own
`timeout-minutes`. `build-test` is at 30 minutes, twice a warm run of 12.7 min
(run 36558912722); `coverage-baseline` compiles nothing and is at 15 minutes.

`tests/runner_placement/placement_cases.rs` holds the ceilings to the files: it
asserts an exact inventory of the jobs that can land on Ubicloud with their
ceilings, so a change that adds, removes or re-times such a job fails it until
the inventory is updated in the same commit. It does not pin runner
expressions; Concordat's `ubicloud-runner-toggle` rule reads those from the
workflows.

Setting the repository variable `UBICLOUD_RUNNERS` to `off` sends every
Ubicloud job to `ubuntu-latest`. While it is unset, nothing changes.

## Repository layout

`src/` contains the Rust runtime, including window setup, display mapping,
deterministic layout, and software framebuffer drawing.

`docs/` contains the living product, runtime, asset, prompt, graph, user, and
developer documentation. Runtime or workflow changes should keep the relevant
documents current.

`assets/manifests/` contains manifest guidance for generated and processed
assets. Accepted project-bound raster assets require traceable prompt,
validation, and file metadata before runtime use.

`Makefile` exposes repository gates and graph tooling. `make graphs` rebuilds
the generated state graph Scalable Vector Graphics (SVG) files from Graphviz
DOT sources. `make check-graphs` compares regenerated SVG output with the
checked-in files and fails when the generated graph files are stale.

## Module overview

`config` contains compile-time constants for the placeholder runtime:
`VIRTUAL_WIDTH`, `VIRTUAL_HEIGHT`, `INITIAL_WINDOW_SCALE`, and `WINDOW_TITLE`.
The public virtual size is `512x288`, the initial window scale is `3`, and the
current window title is `Agentland`.

`display` contains `PhysicalViewportSize`, `Viewport`, and `VirtualPoint`.
`Viewport::from_window_size` calculates the largest integer scale that fits the
fixed virtual framebuffer into a physical window. `physical_to_virtual` maps
physical coordinates into virtual framebuffer coordinates and returns `None`
for letterbox margins or unfittable windows.

`layout` contains `Rect` and `DashboardLayout`. Geometry is derived
deterministically from configuration constants and local layout constants.
`top_bar()`, `scene_viewport()`, and `stat_cards()` expose the regions used by
the placeholder renderer.

`render::frame` contains `Color` and `FrameBuffer`. `Color` stores red, green,
blue, alpha (RGBA) channel bytes. `FrameBuffer::clear` fills the whole frame,
and `FrameBuffer::fill_rect` performs bounds-checked rectangle drawing.

`render::primitives` contains `render_placeholder_dashboard`. The draw order is
backplate, top bar, scene viewport, then stat cards. `PALETTE` centralizes the
placeholder colours, and `card_accent` maps stat-card indices to their accent
colours.

`app` contains `AppError`, `run()`, `Runtime`, and `AgentlandApp`. This module
owns the `winit` event loop, window creation, `pixels` surface, redraw
scheduling, render calls, and zero-sized resize handling for minimized windows.

## Coordinate systems

Virtual framebuffer space is the deterministic layout space. Its origin is the
top-left pixel, its width is `512`, and its height is `288`. All layout
rectangles and placeholder drawing functions operate in this space.

Physical window space is the operating-system window size in physical pixels.
`Viewport::from_window_size` selects the largest integer scale that fits the
virtual framebuffer inside that physical size.

Any unused physical pixels become letterbox margins around the centred viewport.
`Viewport::physical_to_virtual` must be used for input and hit-testing so
points in those margins are rejected instead of being mapped to dashboard
content.

## Adding a new render region

1. Add named layout constants near the existing constants rather than embedding
   magic numbers in drawing code.
2. Add the region as a `Rect` in `DashboardLayout` when other modules need to
   share the geometry.
3. Add a focused draw function in `src/render/primitives.rs`.
4. Call the draw function from `render_placeholder_dashboard` in the intended
   layer order.
5. Add a unit test in the relevant `tests` module. For rendered regions, draw
   into an in-memory frame and assert stable pixel colours at coordinates
   derived from `DashboardLayout`.

## Testing

Run the full Rust test suite with:

```bash
cargo test
```

Repository gates may wrap this through `make test`, which enables the standard
workspace and feature settings.

Existing coverage includes integer scaling and letterbox mapping in `display`,
deterministic section geometry in `layout`, clipped rectangle drawing in
`render::frame`, placeholder pixel regression checks in `render::primitives`,
and zero-sized surface detection in `app`.

Use `rstest` for parametrized cases when a behaviour has multiple clear input
and output examples, such as viewport scale selection or resize edge cases.

## Asset pipeline

The asset workflow is documented in `docs/imagegen-workflow.md`,
`docs/asset-spec.md`, and `assets/manifests/README.md`.

Codex built-in image generation is a development-time authoring path. The Rust
runtime must not call `image_gen` directly. Runtime code should load only
approved, processed, repository-local assets whose manifests describe prompt
provenance, validation, post-processing, and intended use.

### 3. Manifest and asset validation

Use these Makefile targets for asset pipeline checks:

- `make manifest-check` validates JSON manifest structure, required fields, and
  canonical enum values documented in `docs/asset-spec.md` and
  `assets/manifests/README.md`.
- `make assets-check` runs manifest validation and deterministic asset metadata
  consistency checks. It is the designated extension point: alpha, palette,
  atlas, scale, and runtime-use validation will be expanded here as those
  checks are implemented.

`make assets-check` is a prerequisite of `make all`, so the aggregate
repository gate covers the current manifest-backed asset validation pass
without running manifest validation twice.

#### tools/check_manifests.py

Validates JSON manifests under `assets/manifests/` against the canonical
schema. Public API:

- `parse_args(argv)` — parses the `--root` command-line interface (CLI)
  argument.
- `manifest_paths(root)` — discovers manifests under `assets/manifests/`.
- `load_manifest(path)` — reads and JSON-parses one manifest file.
- `validate_manifest(root, path)` — returns a list of `ValidationError` values
  for one file.
- `validate_manifest_fields(root, data, errors)` — validates a parsed manifest
  dictionary.
- `main(argv, output)` — CLI entrypoint; returns `0` on success and `1` on any
  failure.
- `ValidationError(field, message)` — frozen dataclass for domain validation
  failures.

#### tools/check_assets.py

Extension-point entrypoint that runs `check_manifests.main()` and deterministic
asset-level metadata checks. Intended to accumulate additional alpha, palette,
and atlas checks as they are implemented.

### 4. Bucket and intent-class classification

`docs/asset-spec.md` is the canonical source for manifest `bucket` and
`intent_class` values. Manifests must use the string values below rather than
numeric shorthand.

Buckets:

- `direct-generated-reference`: built-in `image_gen` output kept as reference,
  style-book, or concept art and not loaded by the runtime.
- `generated-source-converted`: built-in `image_gen` output used as source for
  deterministic crops, slices, cleaned sprites, cutouts, texture studies, or
  ornament references.
- `algorithmic`: scripts, Rust code, metadata, palette files, light masks,
  layout, text, charts, validation reports, or other code-owned assets.

Intent classes:

- `reference-only`: human-facing source of truth that is not loaded at runtime.
- `sliceable-source`: image source intended for deterministic crop or slice.
- `ornament-source`: image source intended for trim, plaque, badge, or
  nine-slice extraction.
- `runtime-processed`: cleaned output approved for runtime loading.
- `lightmask-source`: deterministic mask image or generated reference for mask
  placement.
- `layout-reference`: visual reference for spacing, zone naming, or spatial
  hierarchy.

### 5. Prompt templates

`prompts/templates/` contains concrete prompt templates for repeatable
development-time asset generation. Keep prompts specific, visual, and aligned
with `docs/prompt-style-guide.md`. The shared GPT Images 2 standard lives in
`docs/imagegen-workflow.md` and `prompts/templates/README.md`; update both when
the schema or image-generation rules change.

Use the labelled generation schema for new asset prompts unless a narrower
template applies: `Use case`, `Asset type`, `Primary request`, labelled input
images, `Scene/backdrop`, `Subject`, `Style/medium`, `Composition/framing`,
`Lighting/mood`, `Colour palette`, `Materials/textures`, `Text (verbatim)`,
`Constraints`, and `Avoid`.

Use the edit schema for image edits: `Change`, `Preserve`, and `Constraints`.
Repeat the full `Preserve` list on every edit iteration so identity, layout,
palette, lighting, and text-safety invariants remain explicit.

Codex built-in `image_gen` is the default authoring path for generated raster
references and source art. Do not document CLI fallback or API runners as the
normal workflow. Ask before using CLI `gpt-image-1.5` for true transparency,
and do not rely on a destination-path argument for the built-in tool.

For project-bound outputs, copy accepted images from the built-in output area
into the workspace before any code, manifest, or documentation references them.
Every accepted generated image needs a manifest under `assets/manifests/`.

For exact generated text, put the copy under `Text (verbatim)` and specify
typography, placement, size, colour, and `no duplicate text`. Runtime-critical
text such as agent names, statuses, task labels, buttons, and chart labels
belongs in Rust rendering rather than baked into generated images.

For transparent assets, prompt for a perfectly flat chroma-key background.
Automation for chroma-key removal is not yet available, so templates must keep
manual keying as the current workflow until the helper exists under `tools/`
and has validation coverage.

- `character-sheet.md` defines character reference sheets for roster identity,
  silhouettes, accessories, pose language, and cleanup notes.
- `animation-sheet.md` defines animation reference sheets for motion studies,
  pose sequences, timing notes, and sliceability checks.
- `prop-cutout.md` defines isolated prop cutout prompts for chroma-key cleanup,
  bounds recording, palette normalization, and atlas promotion.
- `environment-sheet.md` defines environment reference sheets for room layouts,
  material zones, lighting placement, and background-layer planning.
- `ui-ornament.md` defines user interface (UI) ornament references for frames,
  plaques, tabs, badges, dividers, and nine-slice candidates.
- `edit-invariants.md` defines edit prompts that preserve approved identity,
  composition, palette, lighting, and text-safety constraints.
- `transparent-chromakey.md` defines flat chroma-key prompts for deterministic
  local background removal and alpha validation.

### 6. Planned tools

The intended post-processing tool surface is listed in the `docs/asset-spec.md`
"Post-processing scripts" section. Several tools are marked *(planned)* there,
including chroma-key removal, palette normalization, transparent-bounds
cropping, sheet slicing, nine-slice extraction, sprite packing, and light-mask
generation. Do not document those planned scripts as available commands until
the corresponding files exist under `tools/`.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Mutation testing

`.github/workflows/mutation-testing.yml` runs cargo-mutants daily over what
changed, and over everything when started by hand, through the shared
`shared-actions` workflow. It is informational: a surviving mutant points at a
test gap and blocks nothing.
