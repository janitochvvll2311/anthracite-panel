# anth-tui

The terminal client for the Anthracite declarative UI. It is the first slice of
phase 3 in [`docs/design/32-declarative-ui.md`](../docs/design/32-declarative-ui.md):
a shell (sidebar, tabs, status, content) and a renderer for the semantic tree in
OpenTUI, with two live views and an explicit fallback for Web modules.

The TUI is a client of the engine, like `anth`. It speaks HTTP over the engine's
Unix socket and does not link the daemon.

## Build and run

The renderer is OpenTUI's native library. It is not committed; fetch the archive
for the host first:

```bash
scripts/fetch-opentui.sh          # into vendor/opentui-native/, gitignored
(cd tui && cargo run -- --socket ../demo/state/engine.sock)
```

With the demo panel running (`scripts/dev.sh`) the socket is
`demo/state/engine.sock` from the repository root, `../demo/state/engine.sock`
from `tui/`. `--socket` falls back to `ANTH_SOCKET`, then
`/run/anth/engine.sock`.

The archive holds the static and shared libraries and the license notices. It
bundles FFmpeg (LGPL-2.1-or-later); a release that redistributes the binary must
ship those notices, or the native library must be built without video.

## Keys

| Key | Action |
| --- | --- |
| `q`, `Ctrl+C` | quit |
| `Tab`, `Shift+Tab` | move focus |
| `j`/`k`, arrows | move in the focused list or table |
| `Enter` | open a directory or the selected view |
| `u`, `Backspace` | parent directory |
| `1`–`9` | open the nth sidebar view |
| `r` | refresh |
| `x` | close the current tab |
| `?` | show the key summary in the status line |

## Tests

```bash
(cd tui && cargo test)
```

The shell tests use OpenTUI's `TestApp`: frames render without a terminal and
assertions read the painted cells. Nothing in the test suite needs a TTY or a
running engine; the fixture implements the same `Source` trait as the socket
client.

## Scope of this slice

- Files (`org.anthracite.fs`) is a live table: directories open, `u` goes up,
  `r` refreshes.
- Accounts (`org.anthracite.accounts`) is the second live table.
- Every other `panel.view` degrades to an explicit message: the TUI does not
  mount Web modules. This is the escape hatch in the design, not a silent
  failure.
- The adapter reads the demo app routes directly. The shared wasm runtime and
  the XML-driven tree replace it in phase 4; the renderer consumes the tree
  either way.

The data fetch is synchronous on the UI thread. The socket is local and the
engine answers in milliseconds, so the spike keeps the shell simple; a wedged
engine is bounded by the client's 30-second timeout. Moving the fetch to a
worker is part of the runtime phase.

## Why its own workspace

The OpenTUI native link must not leak into `sdk/rust`, where `cargo test
--workspace` runs on machines without the archive. The TUI also enables
`anth-cli` with `default-features = false`, so it uses the socket `Client`
without pulling the `cargo-anth` developer toolchain. `docs/design/10-workspace.md`
records the edge.
