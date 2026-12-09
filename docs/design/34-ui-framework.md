# 34 — A Rust + WebAssembly UI framework

> **Status:** accepted as the V1 direction on 2026-12-09. This document supersedes
> [32](32-declarative-ui.md) as the long-term UI contract; 32 remains the record
> of the XML spike. The semantic tree survives; the XML-first authoring does not.

## 1. Goal

An app writes its UI once, in Rust, and compiles it to a WebAssembly component.
Every platform client interprets that component into its own widgets:

```
App (Rust + anth-ui)
  view(state) -> Tree
  update(event) -> state + effects
  compiled to a wasm component
              │  anth:ui@1
              ▼
Platform host (trusted)
  wasmtime (TUI) · WebAssembly + jco (Web)
  interprets Tree → widgets
  delivers events · executes effects · applies theme
```

The app never imports the DOM, a terminal or a native toolkit. The shared
artifact is the wasm component; the platform owns the implementation.

This is the MAUI shape: shared UI plus platform handlers. The difference is that
the shared layer is Rust, and the immutable contract is a wasm ABI rather than
XAML compiled to IL.

## 2. Decisions

These are binding for V1:

1. **Hosts:** Web and TUI only. Desktop is explicitly out of V1; the ABI must not
   preclude it.
2. **Authoring:** a Rust builder API. A macro may generate the ABI exports and
   sugar later; the builder is the contract.
3. **Layout:** each host uses its real layout engine (CSS, Yoga, native). Rust
   exposes a portable layout abstraction; there is no shared layout engine and no
   pixel parity.
4. **Components:** a core set of composable components in `anth-ui`. App-defined
   components are Rust functions over that set. No dynamic component registry in
   V1.

The app's UI is **untrusted code**. It runs in the host's wasm sandbox on every
platform, including native ones. The host, the engine and the platform widgets
are trusted.

## 3. Layers

| Layer | Where | Trust |
| --- | --- | --- |
| App UI: state, `view`, `update`, core components | wasm component | untrusted |
| Host: wasm runtime, event loop, effects, layout, widgets | platform client | trusted |
| Engine: operations, data, grants, audit | `anth-engine` | trusted |

The host is a client, not the engine. The panel is one host; `anth-tui` is
another. A host embeds no app logic and does not read the app's Rust source.

## 4. The app artifact

An app UI is a Rust crate compiled to a WebAssembly component:

```text
ui/
  Cargo.toml
  src/lib.rs          # state, view, update
  app.wasm            # built artifact, a component
```

The bundle manifest names it:

```toml
[ui]
abi = "anth:ui@1"
module = "ui/app.wasm"
sha256 = "…"
capabilities = ["fs.read"]
```

The bundle is signed like any other app asset. The same bytes run in the Web host
and the TUI host. A host rejects an artifact whose ABI version or signature it
does not accept.

## 5. The ABI

The ABI is a WIT package, `anth:ui@1`. The tree is a flat node table, not a
recursive type: it is cheap to serialize, easy to compare and safe for limits.

```wit
package anth:ui@1;

interface types {
  record context {
    platform: string,          // "web" | "tui"
    width: u32,
    height: u32,
    scale: f32,
    theme: string,             // "dark" | "light" | "terminal"
    capabilities: list<string>,
  }

  record node {
    id: u32,
    kind: string,              // "view" | "text" | "table" | ...
    props: string,             // encoded per kind; JSON in V1
    children: list<u32>,
    role: option<string>,      // accessibility
    label: option<string>,
  }

  record tree {
    root: u32,
    nodes: list<node>,
  }

  record event {
    kind: string,              // "press" | "change" | "submit" | "focus" | ...
    node: option<u32>,
    payload: string,           // encoded per kind; JSON in V1
  }

  record effect {
    kind: string,              // "call" | "notify" | "navigate" | ...
    payload: string,
  }

  record update {
    tree: tree,
    effects: list<effect>,
  }
}

interface host {
  call: func(op: string, params: string) -> result<string, string>;
}

world app {
  import host;
  export init: func(context: types.context) -> types.update;
  export event: func(event: types.event) -> types.update;
}
```

- **State** lives in the wasm instance. The host keeps the instance alive and
  never inspects the state.
- **Events** carry a stable node id. The host normalizes platform input; the app
  never sees keys or DOM events unless it asks for a generic `key` event.
- **Effects** are executed by the host: `call` goes to the engine, `notify` to the
  platform, `navigate` to the host. Unknown effects fail the event, not the host.
- **Limits:** node count, tree size, event size and payload size are bounded by
  the host and by the build-time validator.
- **Versioning:** `anth:ui@1` is immutable. Additive changes get a new package
  version; a host advertises the range it accepts.

JSON in `props`/`payload` is a V1 choice for debuggability. A later version can
move to CBOR or typed records without changing the tree model.

## 6. Authoring

The builder API is plain Rust:

```rust
use anth_ui::prelude::*;

struct Files {
    path: String,
    entries: Vec<Entry>,
}

fn view(state: &Files, _ctx: &Context) -> Element {
    Column::new()
        .padding(4)
        .gap(2)
        .child(Text::new(format!("Files — {}", state.path)).role(Role::Heading))
        .child(
            Table::new(["Name", "Kind", "Size"])
                .rows(state.entries.iter().map(Entry::cells))
                .on_activate(Msg::Open),
        )
        .child(
            Row::new()
                .gap(2)
                .child(Button::new("Up").on_press(Msg::Up))
                .child(Button::new("Refresh").on_press(Msg::Refresh)),
        )
        .into()
}

fn update(state: &mut Files, msg: Msg) -> Effects {
    match msg {
        Msg::Up => {
            state.path = parent(&state.path);
            Effects::call("fs.list", &state.path)
        }
        Msg::Open(row) => {
            state.path = join(&state.path, &state.entries[row].name);
            Effects::call("fs.list", &state.path)
        }
        Msg::Refresh => Effects::call("fs.list", &state.path),
    }
}

anth_ui::app!(Files::new, view, update);
```

- The V1 core set is composable: `View`, `Row`, `Column`, `Spacer`, `Text`,
  `Button`, `TextInput`, `Table`, `Tabs`. They compose through children; named
  slots can arrive later.
- An app component is a Rust function returning `Element`. Composition happens
  in Rust at build time; there is no runtime component registry.
- Props are semantic: `variant`, `tone`, `density`, `emphasis`, `role`. No colors,
  no CSS, no platform handles.
- The `anth_ui::app!` macro generates the WIT exports; it is not an authoring
  language. A future macro can add builder sugar without changing the ABI.

## 7. Layout

Layout is real per platform. `anth-ui` abstracts only the portable subset and
never computes the final geometry:

- **Rust API:** direction, gap, padding/margin, grow, fixed logical size,
  min/max, align, justify, overflow. No absolute positioning, z-index or CSS.
- **Hosts:** Web maps to CSS flexbox; TUI maps to OpenTUI/Yoga. Text measurement,
  wrapping and font metrics belong to the host.
- **Units:** logical units, not pixels or cells. A host rounds or scales; exact
  sizes are hints, not a promise. Adaptive layouts use `grow`, alignment and the
  `Context` viewport, not magic numbers.
- **No layout queries in V1.** The app cannot ask for a measured rectangle; that
  would force a measurement round-trip and leak platform details.
- **Parity** is of information and behaviour, not pixels. Snapshots are per host.

A shared layout engine can be added later behind the same builder if a real need
appears; it is not V1.

## 8. Hosts

### Web

- TypeScript host; loads the wasm component in a Worker; `jco` if the artifact is
  a component, otherwise plain `WebAssembly`.
- Renders DOM nodes; CSS flexbox; ARIA from `role`/`label`; CSS variables from the
  theme; input and IME handled by the browser.
- Serves as the panel's UI host and as a standalone dev host.

### TUI

- Rust host; wasmtime component; instance limits and fuel.
- Renders OpenTUI widgets; Yoga layout; focus and keys handled by the host;
  `TestApp` for headless snapshots.
- The `anth-tui` client becomes a host, not a renderer for two hardcoded views.

### Host contract

A host implements, per primitive:

- create/update/remove a widget from a node; apply props; apply theme;
- map host input to semantic events; own focus, scroll, selection and composition;
- execute effects; enforce capabilities and limits;
- reject unknown kinds with an explicit host error, never a panic.

There is no desktop host in V1. The ABI is platform-neutral, so a future native
or WebView desktop host is additive.

## 9. Theming and accessibility

- **Theme:** semantic tokens (`surface`, `muted`, `accent`, `danger`, `density`,
  `radius`, `spacing`) are resolved by the host. Apps choose roles, not colors.
  `Context.theme` selects dark/light/terminal; the host owns the mapping.
- **Accessibility:** every node can carry `role`, `label` and `description`. Web
  maps them to ARIA; TUI maps them to focus order and the status line; a host
  without a capability degrades explicitly.

## 10. Security

- The app wasm is untrusted. It has no DOM, filesystem, network, clock or random
  access unless the ABI grants it.
- `host.call` accepts only operations the app declares; the host forwards them to
  the engine, which enforces grants and audit. The host never proxies arbitrary
  HTTP.
- wasmtime fuel/memory/epoch limits on native; a Worker and the browser sandbox on
  Web. Tree and payload sizes are bounded.
- The bundle signature and the ABI version are checked before instantiation.
- The XML of the spike, if kept as an optional authoring format, is untrusted
  input: no DTD, no entities, size/depth limits, text by value.

## 11. Testing

- **App conformance:** a wasmtime harness loads the component, sends a scripted
  event sequence and compares the tree and the effect list against golden JSON.
  It needs no TTY, browser or engine.
- **Host handlers:** a mock host records the primitive commands; the same script
  runs against the Web and TUI handlers. Drift is a failing command log.
- **Snapshots:** TUI cells through `TestApp`; Web DOM through Playwright.
- **Limits and fuzzing:** oversized trees/events, unknown props, malformed wasm,
  fuel exhaustion; the host must fail closed.
- **Parity:** the same component and event sequence produce the same semantic
  tree and the same effects in both hosts. Layout is compared per host.

## 12. Phases

| # | Scope | Exit criteria |
| --- | --- | --- |
| 1 | This document and the ABI | WIT world, tree, events, effects, limits and versioning agreed |
| 2 | `anth-ui` builder, core components, tree, headless host | a demo app compiles to wasm; golden trees and effects; no platform code |
| 3 | TUI host | Files renders from the wasm; navigation and refresh; cell snapshots |
| 4 | Web host | the same wasm and the same events; DOM snapshots; parity suite green |
| 5 | Effects and capabilities | `call` reaches an app operation through the engine; denial is explicit; limits enforced |
| 6 | Tooling and packaging | `cargo anth ui new/build/check`; signed bundle; both hosts load it |

V1 is done when one view, authored once, runs from the same signed wasm on Web and
TUI, navigates and mutates through an operation, and passes the conformance and
host suites.

## 13. Non-goals for V1

- Desktop host (native or WebView).
- Dynamic component libraries or a registry.
- Async/streams in the ABI.
- A shared layout engine or pixel parity.
- XML authoring as the primary contract.
- Hot reload beyond rebuild-and-reload.
- Arbitrary platform APIs exposed to apps.

## 14. Open questions

- Focus ownership: host-only first, or an app-declared focus order?
- Theme token set and whether `Context` carries a full palette.
- Props encoding: JSON for the whole V1, or JSON for V1 and CBOR in V1.1?
- Does the panel embed the Web host in its current shell, or start as a separate
  Web host and integrate later?
- State persistence on host restart: recreate from scratch or snapshot the wasm?
- Package names and the publishing boundary between `anth-ui` and the panel.

## 15. Relationship to 32 and 33

- **32** remains the record of the XML spike. Its semantic tree, primitives,
  parity table and escape hatch are inputs to this design. The XML document is no
  longer the contract; the wasm component is.
- **33** (Lumbre UI) remains a Web-renderer evaluation. Lumbre can be a handler
  implementation behind the Web host; it is not the framework.
