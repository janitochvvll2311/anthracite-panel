# 32 — A declarative UI contract for Web and TUI

> **Status:** accepted for the `feat/declarative-ui` spike on 2026-12-08. It is
> not a commitment to a release until the spike meets the exit criteria in §9.
> The design decisions in this document are binding for the spike only.

## 1. Problem

The Web UI and the planned TUI would otherwise be two unrelated
implementations. Today an app contributes a Web UI as an opaque JavaScript
module mounted in a sandboxed iframe:

- `[[slot]]` carries `module` + `sha256`;
- the panel fetches the bytes and runs them in a frame with a scoped `fetch`;
- the engine stores the contribution and serves the asset, nothing else.

That works for the Web, but a terminal cannot mount a DOM module. Duplicating
every view in Rust would guarantee two styles, two behaviours and two bugs.

The CLI already follows the opposite model: WIT gives the shape, the manifest
chooses the surface, and the command is derived from an operation. The proposal
is to give the UI the same treatment: **one declarative definition, two
renderers**.

## 2. Principles

1. **The UI is another surface over operations**, like the CLI and HTTP. A view
   references `interface#function`, never a URL or a script.
2. **The author writes the XML.** The definition is explicit, not inferred from
   WIT at runtime. Tools validate it; the renderer never guesses.
3. **Semantic primitives, not pixels.** No CSS, no absolute positioning, no
   author-defined painting. Customisation is composition, typed attributes and
   behaviour.
4. **One semantic tree, two renderers.** Web and TUI map the same tree to their
   widgets and themes.
5. **Behaviour is shared.** Expressions and reducers run in a platform WebAssembly
   runtime; per-component behaviour is an app-authored wasm module. The same
   bytes run in both clients.
6. **Authoritative logic stays in the app.** Client behaviour is for interaction
   and optimistic UX; mutations and validation are operations executed by the
   app inside the engine sandbox.
7. **The Web shell is not replaced.** XML views render inside the existing
   panel: topbar, sidebar, tabs, windows, FAB, modals and tokens stay.
8. **The escape hatch stays.** Web modules remain valid for views that cannot be
   expressed declaratively; the TUI degrades with an explicit message.

## 3. Layers

```
operations          WIT + manifest routes/CLI     (authoritative)
      ▲ call(op, params)
UI runtime          ui-runtime.wasm               (platform)
      ▲ events / effects
view definition     ui/app.xml + components        (author)
      ▲
Web renderer        panel shell + tokens           (client)
TUI renderer        OpenTUI shell + theme          (client)
```

The Web renderer targets a small `WidgetAdapter`; the current panel components are
the first implementation. Lumbre UI is a candidate implementation of that adapter
and is evaluated separately in [33](33-lumbre-ui-evaluation.md). It is not the
base of the schema or the runtime.

## 4. Contract

### 4.1 Manifest

```toml
[ui]
schema = 1
source = "ui/app.xml"
sha256 = "…"

# Optional: app-authored behaviour, one module per component (see §6).
[[ui.behavior]]
component = "confirm-button"
source = "ui/confirm-button.wasm"
sha256 = "…"
```

The engine validates the shape, the hashes and the operation references; it
never interprets the XML. The asset joins the same hash-pinned route as slots
and icons, with `ETag` and immutable caching. The engine does not learn slot
names or widget types.

### 4.2 Document

```xml
<ui:views xmlns:ui="https://anthracite.dev/ui/1" schema="1">
  <ui:component name="confirm-button" params="label: string, action: handler">
    <ui:button variant="danger" on-press="action">
      <ui:text value="label"/>
    </ui:button>
  </ui:component>

  <ui:view id="users" title="Users" call="example:accounts/list@1.0.0#all">
    <ui:table result="rows">
      <ui:column field="name" label="Name"/>
      <ui:column field="role" label="Role"/>
    </ui:table>
  </ui:view>

  <ui:view id="user-new" title="New user">
    <ui:form call="example:accounts/create@1.0.0#create">
      <ui:field name="name" type="text" required="true"/>
      <ui:field name="role" type="enum" values="admin,operator"/>
      <ui:field name="password" type="secret"/>
      <ui:actions>
        <ui:submit label="Create"/>
        <ui:cancel/>
      </ui:actions>
    </ui:form>
  </ui:view>
</ui:views>
```

Rules:

- `schema` is mandatory and negotiated; unknown major versions are refused.
- `call` and `on-*` handlers name `interface#function` or a local handler.
- Field types v1: `text`, `secret`, `number`, `boolean`, `enum`, `file`
  (stretch), `datetime` (stretch).
- Layout v1: `row`, `column`, `grow`, `gap`, `padding`, `align`, `basis`.
  Web maps to CSS flexbox, TUI to Yoga; `position`, `order` and wrapping beyond
  a simple row are out.
- Strings are message keys when they start with `@`; localisation is a renderer
  concern.
- No DTD, no external entities, bounded size and depth.

### 4.3 Validation

`anth app check` and `anth-conformance` validate:

- the document against the XSD/IR;
- every `call`, field binding and component reference;
- every component parameter, slot and handler;
- the hashes in the manifest;
- capability compatibility: primitives the target renderer does not implement
  are reported as warnings, not errors.

## 5. Operations and data

A view binds to operations from the app's WIT surface. The manifest already
maps them to HTTP routes and CLI verbs; the UI adds a third projection.

- **v1:** the XML declares its fields explicitly and binds them to the operation
  parameters. No runtime WIT parsing, no schema inference.
- **Optional:** a generated `ui/operations.json` (params/result as JSON Schema)
  lets the renderer derive fields and validate values. It is an optimisation,
  not a requirement.

The authority is always the operation: the app validates again and the engine
enforces grants. The UI can hide or disable, never grant.

## 6. Behaviour

### 6.1 Expressions

`visible`, `disabled`, `validate` and simple `compute` bindings use a small
expression language over the view state and a read-only session:

```xml
<ui:field name="role" visible="session.role == 'admin'"/>
<ui:field name="port" validate="value >= 1 && value <= 65535"/>
```

The evaluator lives in `ui-runtime.wasm` (platform, signed, versioned). Both
clients instantiate the same bytes, so semantics cannot drift.

### 6.2 Runtime

`ui-runtime.wasm` owns:

- expression evaluation;
- the reducer for local state;
- effect application (`call`, `navigate`, `notify`, `close`);
- form validation that needs no server.

It is one artifact per UI schema version, not per app.

### 6.3 Per-component behaviour

An app may ship a behaviour module for a component:

```wit
world ui-behavior {
  export handle: func(event: event, state: json) -> result<outcome, error>;
  import call: func(op: string, params: json) -> result<json, error>;
  import context: func() -> context;
}
```

```json
{
  "state": { "step": 2 },
  "effects": [
    { "kind": "call", "op": "example:accounts/create@1.0.0#create", "params": {} },
    { "kind": "navigate", "view": "users" },
    { "kind": "notify", "tone": "success", "message": "User created" }
  ]
}
```

- The host exposes only `call` (operations the app already declares), `context`
  and, later, streams. No filesystem, no network, no DOM.
- Fuel, memory and wall time are bounded per event, as in the engine.
- Web runs the module in a worker; the TUI runs it in `wasmi` or wasmtime.
- Behaviour is per component, resolved by `[[ui.behavior]]`; packaging and
  signing are part of the bundle.

### 6.4 Authority

Mutations go through operations. Optimistic updates are allowed, but a rejected
operation rolls the view back. The server is the only source of truth.

## 7. Parity

| Shell element | Web today | TUI target | Strategy |
| --- | --- | --- | --- |
| Topbar: health, actions | yes | status line | same semantics, different widget |
| Sidebar with groups | yes | yes | same navigation tree |
| Tabs | yes | yes | tab bar |
| Floating/detachable windows | yes | no | TUI uses panes/splits; no pretend detach |
| FAB | yes | partial | key binding / action menu |
| Modals | yes | yes | centred dialog |
| Responsive viewport modes | yes | n/a | Web only |
| Manager / audit / settings | yes | yes | shell views, not app XML |
| Icons | SVG | glyphs | per-client icon map |
| Web modules | yes | no | escape hatch; TUI shows a fallback |
| Design tokens | CSS vars | ANSI/OpenTUI theme | 1:1 semantic token map |

Parity is of information and behaviour, not pixels. The Web shell keeps its
current design; XML renders in the content area.

## 8. Components and libraries

- A component is defined in XML with typed `params`, optional named `slots`,
  and behaviour. It composes primitives and other components; recursion is
  bounded.
- Components can be published as a versioned library: namespace, semver, signed
  asset, transitive dependencies. The XML references `pkg@version`, never an
  arbitrary import.
- Styling is semantic (`variant`, `tone`, `density`, `emphasis`); each renderer
  maps it to its theme. No CSS from the author.

## 9. Phases and exit criteria

Each phase is one PR into `feat/declarative-ui`. Nothing goes to `main` until the
spike meets the exit criteria.

| # | PR | Scope | Acceptance |
| --- | --- | --- | --- |
| 1 | `feat(ui): contract and assets` | `[ui]` in the manifest, `ui` asset type, XSD/IR, conformance validation | a valid XML is served hash-pinned; an invalid one fails with file/line |
| 2 | `feat(panel): declarative renderer` | DOM renderer inside the current shell, using existing tokens; `xml` views coexist with `module` | users and store views render in tabs; shell unchanged |
| 3 | `feat(tui): minimal shell and renderer` | sidebar, tabs, status, content in OpenTUI; same two views | same information and actions as the Web; no detach/viewport |
| 4 | `feat(ui): shared runtime` | `ui-runtime.wasm`: expressions, reducer, `navigate` | same XML + state yields the same semantic tree in both clients |
| 5 | `feat(ui): component behaviour` | per-component wasm, registry, host `call`; `confirm-button` | same module in Web worker and `wasmi` produces the same outcome |
| 6 | `feat(ui): component library` | typed components, slots, signed library, dependencies | one component reused by two apps; no author CSS |
| 7 | `feat(ui): migration and conformance` | migrate accounts, store, logs; DOM + cell snapshots; docs | conformance suite green; coverage measured; escape hatch documented |

**Exit criteria for proposing the next minor:**

- at least three official views render from XML on Web and TUI;
- one component library is consumed by two apps;
- the same semantic tree is asserted for both renderers;
- no regression in the current panel design or navigation;
- documented performance: first paint, event round-trip, wasm size;
- docs, examples and a migration guide.

If the criteria are not met, the branch is archived and `main` is untouched.

## 10. Non-goals

- Replacing the Web shell or its design.
- CSS or arbitrary author styling.
- Arbitrary JavaScript in the TUI.
- Full offline mode or state synchronisation.
- Full shell parity in the TUI (detachable windows, responsive viewports).
- Inferring the UI from WIT at runtime in v1.

## 11. Risks

- **Scope:** XML + expressions + wasm + components is a UI platform. v1 must be
  small.
- **Renderer divergence:** only a shared semantic tree and a conformance suite
  keep Web and TUI honest.
- **Debugging:** a wasm handler failing in two hosts is hard; trace effects and
  provide a headless runner.
- **Authoring:** XML plus wasm is demanding; XSD, linter, errors with line/column
  and a preview are mandatory.
- **Security:** the client wasm is untrusted; host calls must be an allowlist of
  operations, and secrets must never enter state or logs.
- **Packaging:** every UI asset and behaviour module is signed and hashed; a
  component library adds dependency resolution to the bundle.

## 12. Decisions recorded for the spike

- A shared runtime, not two evaluators.
- Behaviour per component.
- Layouts allowed, with a fixed flexbox subset.
- The Web-module escape hatch stays.
- Components are publishable as a reusable library.
- XML is authored by the app author; customisation is composition, attributes
  and behaviour, never CSS.
- Offline is basic: the engine is expected to be reachable; mutations are
  blocked without it.
