# AGENTS.md

## What this is

Anthracite is a headless engine that composes apps; a panel is the application
that hosts them. Read `DESIGN.md` first: it is the architecture of record and its
decision log is binding. The user, operator and app-author manual is
`docs/guide/README.md`; it describes the shipped behaviour and links back here
and to the design where the reason matters. The engine, panel and integration
tests are Linux-only (uids, Landlock, PTY).

## State

`v0.8.2` is the current release: the `v0.8.1` store-in-base change plus the
dependency security fixes (`zip` 9.8.2, `wasmtime` 48.0.10) and the SDK tooling
cleanup (TypeScript 5.9.3, refreshed generated client and `hello` component).
The six public crates and the six `@anth-panel/*` packages are published at
`0.8.2`.

`v0.8.0` is the App SDK (`cargo anth` / `anth` and `bunx @anth-panel/cli`); its
contract is `docs/design/31-sdk-distribution.md` and ADRs 0013–0018. `v0.7.0` is
the edge line: manifest v4, sandbox L1 and the five edge apps. Previous lines
are preserved in the design, the guide and the feature reports; their tags are
not guaranteed to exist. Do not copy code from an old line.

## Tags

Intermediate publishes of a version append a letter: `vX.Y.Za`, `vX.Y.Zb`,
`vX.Y.Zc`, in order, with no separator (as `v0.3.0a` did). The unsuffixed
`vX.Y.Z` is the **final** publish of that version and is cut last, once the line
is done: the suffix means "not final yet", not "after the release". The letter is
the publish count, not a stability label. Do not add more `-pre.N` tags.
`v0.7.0` is the final tag of the 0.7 line; the next line starts at `v0.8.0a`.
A tag is cut from the branch it publishes and is never moved or reused.

## Toolchain

- Rust `1.99.1` (`rust-toolchain.toml`).
- Targets in the toolchain: `x86_64-unknown-linux-musl` and
  `wasm32-unknown-unknown`. **Apps build for `wasm32-unknown-unknown`**;
  `wasm32-wasip2` links WASI and every app built with it would fail the world
  check.
- `wasm-tools` `1.263.0` wraps the module into a component and feeds the codegen.
  `cargo-component` is not needed.
- Bun `1.4.4`.
- The four Rust workspaces share one `build.target-dir` through the root
  `.cargo/config.toml`. Do not add per-workspace targets.
- There is **no root `Cargo.toml` and no root `package.json`**: run `cargo` inside
  a workspace (or with `--manifest-path`) and `bun install` in each package.
  A bare `cargo fmt --all` or `bun run build` at the repo root does not work.

## Workspaces

Four Rust workspaces and their Bun packages. They are separate on purpose: a
dependency that should not exist becomes unrepresentable instead of discouraged.

- `engine/` — the platform: `contract`, `runtime`, `compose`, `auth`, `api`,
  `daemon`, `error` and `bundle`. Builds `anth-engine`; `error` and `bundle`
  are the small public crates the SDK tools share.
- `sdk/rust/` — `guest` (wasm apps), `panel` (panels), `client` (generated
  HTTP/CLI clients), `cli` (the `anth` commands), `service` (native services),
  `conformance` and `signer` (the offline tools), `cargo-anth` (the app developer
  CLI behind `cargo anth` and `anth app ...`).
- `panel/backend/` — the official panel binary; links the SDK, mounts the engine
  router, wires the CLI and embeds `panel/frontend/dist`.
- `apps/` — app bundles. Its own workspace; never built for the host. Only
  `hello` is a member; the system apps build through `apps/<app>/build.sh` and
  the demo bundles through `demo/emulator`.
- Bun: `sdk/ts/*` (panel, client, cli, create-app, bun-plugin, wit),
  `panel/frontend/`, `apps/*/frontend/`.

`demo/emulator/` and `demo/sessions/` are standalone manifests with their own
`[workspace]`; CI tests them separately. The demo's eight system apps share the
emulator binary under the real app ids.

The forbidden edges are listed in `docs/design/10-workspace.md` and checked in CI:

```bash
bun scripts/check-edges.mjs
```

`panel/backend` must not depend on `engine/*` directly, `engine/*` must not depend
on the SDK/panel/apps, and apps must not depend on the panel SDK.

## Commands

```bash
# Build
cargo build --manifest-path engine/Cargo.toml -p anth-engine
cargo build --manifest-path sdk/rust/Cargo.toml -p anth-cli -p anth-signer -p anth-conformance
(cd panel/frontend && bun install && bun run build)   # required: the panel embeds dist
cargo build --manifest-path panel/backend/Cargo.toml

# Test (the three main Rust workspaces)
(cd engine && cargo test --workspace)
(cd sdk/rust && cargo test --workspace)
(cd panel/backend && cargo test --workspace)

# Test the demo tools and the Bun packages
cargo test --manifest-path demo/emulator/Cargo.toml
cargo test --manifest-path demo/sessions/Cargo.toml
(cd panel/frontend && bun test)
(cd sdk/ts/panel && bun test)
(cd sdk/ts/client && bun test && bun run typecheck)

# A single Rust test binary or case
(cd engine && cargo test -p anth-api --test golden)
(cd sdk/rust && cargo test -p anth-cli --test doctor)
(cd sdk/ts/panel && bun test src/<name>.test.ts)

# Format and lint (must run per workspace; root has no manifest)
(cd engine && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings)
(cd sdk/rust && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings)
cargo fmt --manifest-path panel/backend/Cargo.toml --all --check
cargo clippy --manifest-path panel/backend/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path apps/Cargo.toml --all --check
cargo fmt --manifest-path demo/emulator/Cargo.toml --all --check

# CI also lints/tests the engine's parser feature
(cd engine && cargo clippy -p anth-contract --features parse --all-targets -- -D warnings)
(cd engine && cargo test -p anth-contract --features parse)
```

Codegen and committed artifacts:

```bash
# WIT -> generated Rust/TS clients and the app command table
bun scripts/codegen.ts apps/hello --check    # CI gate
bun scripts/codegen.ts apps/hello            # regenerate

# Rebuild hello's component and fail if the committed wasm/manifest hash drifted
scripts/build-app.sh --check apps/hello
```

Generated clients, `apps/hello/wasm/app.wasm` and the app `frontend/dist/*.js`
modules are committed. Edit the source or the generator, never the generated
output by hand. CI runs `scripts/build-app.sh --check` and `git diff --exit-code`.

Dev, demo and end-to-end:

```bash
# Panel dev server (rebuilds the shell when it is stale), 127.0.0.1:5173
scripts/dev.sh
# ANTH_DEV_LISTEN=0.0.0.0:5173 makes it --allow-remote; demo config is unsigned

# Demo bundles (only needed after editing a frontend)
apps/build-frontends.sh
cargo build --manifest-path demo/emulator/Cargo.toml --release
cargo run --manifest-path demo/emulator/Cargo.toml --release --bin bundle-emulator -- \
    --binary target/release/host-emulator --out demo/dist

# Browser e2e needs a running panel past first boot and its operator password
(cd tests/e2e && bun install)
(cd tests/e2e && ANTH_PANEL_URL=http://127.0.0.1:5173 ANTH_PANEL_PASSWORD=... bun run test)
```

Release and bundle gates (keep for bundle/signing/composition changes):

```bash
scripts/acid-test.sh          # external bundle: build, sign, install, compose, serve, answer
scripts/sdk-cli-test.sh       # a project in /tmp builds, signs and verifies
scripts/release-sdk.sh --check
scripts/release-npm.sh --check
scripts/release.sh --key <private-key> [--out release]
scripts/release-variants.sh --release <signed-release-dir>
scripts/release-images.sh --variants <staged-variants-dir>
scripts/release-bundles.sh --release <signed-release-dir> [--out <dir>]
scripts/release-ghcr.sh --images <release-images-dir> --public   # skopeo login first
```

A release build of the panel fails without `panel/frontend/dist`, by design.
Scratch state and build work goes in `/tmp/anthracite-panel`, never the `/tmp`
root.

## Rules

- No feature logic in the engine. Files, terminals, processes, network, storage
  and accounts are apps.
- The engine serves no UI, owns no slot, and never hands a filesystem path to an
  app.
- The engine must not assume its client runs in the same process.
- Docs are written in English.
- The `demo` and `demo-sessions` variants carry all eight emulated system
  bundles under the system app ids. A demo with fewer is not a release.
- Do not hand-edit generated clients, committed `dist` modules or `hello`'s
  committed component; update the source/generator and re-run the command.
- Do not switch, merge or rebase branches unless asked.
