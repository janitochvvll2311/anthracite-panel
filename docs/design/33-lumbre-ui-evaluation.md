# 33 — Lumbre UI as the base for the Web renderer

> **Status:** evaluation for the `feat/declarative-ui` spike. No code depends on
> this decision yet. It records whether Lumbre UI should be the Web component
> layer and whether the spike should wait for its first version.

## 1. Executive summary

Lumbre UI is a **styled Web Components library** (Lit 3 + TypeScript) with its
own token pipeline, router and documentation. It is a good candidate for the
*component layer* of the Web renderer and for a future shared design system.

It is **not** a declarative UI runtime: it has no schema, no XML, no operation
bindings, no expression engine and no renderer. Those remain ours.

**Recommendation:** do not block the spike on Lumbre v1. Build the Web renderer
behind a small **widget adapter** and keep the current panel components as the
first implementation. Adopt Lumbre behind that adapter once it meets the
adoption checklist in §8. Waiting for v1 would put the critical path behind a
five-day-old library that still lacks the table and a stable form API, and whose
styled components would require a visual migration of the official panel.

## 2. What Lumbre UI is

| Item | Fact |
| --- | --- |
| Repository | `janitochvvll2311/lumbre-ui`, **private** |
| Created | 2026-12-03; last push 2026-12-07; very active (commit `#73`) |
| License | MIT |
| Stack | Bun 1.4.4, Lit 3, TypeScript strict, Vite, Vitest + Playwright, axe |
| Packages | `@lumbre-ui/tokens`, `core`, `router`, `components`; all `0.0.0` |
| Distribution | **not published**; `@lumbre-ui/core` exists on npm only as a `0.0.0-stage` placeholder |
| Status | Phases 1–3 complete; next is phase 4 (complex components) or phase 5 (ecosystem, v1.0) |
| Components today | accordion, badge, breadcrumb, button, card, checkbox, cluster, dialog, divider, drawer, dropdown, grid, icon, input, menu, option, page-grid, pagination, radio, radio-group, scrollbar, select, slider, spinner, stack, switch, tabs, textarea, toast, tooltip |
| Missing (phase 4) | `lm-table`, `lm-tree`, `lm-combobox`, `lm-date-picker` |
| Design | Neutral technical, system UI, radius 10, density 40; light/dark via `light-dark()` |
| Theming | DTCG tokens → `--lm-*` custom properties; shadow DOM; `::part()` |
| Form API | `ElementInternals`, `setValidity`; `FormFieldController` still in progress |
| Headless layer | **explicitly out of scope for v1** |
| SSR / router | Supported, but the panel does not need them |

## 3. Fit with the declarative UI plan

The plan in [32](32-declarative-ui.md) separates four layers:

1. operations (WIT + manifest);
2. UI runtime (expressions, reducer, effects);
3. XML view definition;
4. renderers (Web and TUI).

Lumbre only touches layer 4, and only on the Web:

| Layer | Ours | Lumbre |
| --- | --- | --- |
| Operations / bindings | yes | no |
| XML schema / components / expressions | yes | no |
| Shared runtime wasm | yes | no |
| Web widget rendering | yes | **candidate** |
| TUI rendering | OpenTUI | no |

So Lumbre can replace the panel's hand-written widgets **under** the renderer; it
cannot replace the renderer, the schema or the behaviour model.

## 4. Primitive coverage

Primitives v1 from [32 §4.2](32-declarative-ui.md):

| Primitive | Lumbre today | Gap |
| --- | --- | --- |
| button, text, actions | `lm-button`, `lm-icon` | none |
| form, field text/secret/number | `lm-input`, `lm-textarea` | form layout and field semantics (in progress) |
| enum / select | `lm-select`, `lm-option` | stable form integration |
| boolean / switch | `lm-switch`, `lm-checkbox` | none |
| dialog / modal | `lm-dialog`, `lm-drawer` | none |
| tabs | `lm-tabs` | none |
| toast / notify | `lm-toast` | none |
| layout row/column/gap | `lm-stack`, `lm-cluster`, `lm-grid`, `lm-page-grid` | flexbox subset mapping |
| **table** | **no** (`lm-table` is phase 4) | **blocking for the panel** |
| log / stream | no | build ours |
| file field | no dedicated control | build ours |
| tree | no (phase 4) | needed for files later |
| code / terminal | no | escape hatch |

The panel's most common surfaces are tables (manager, apps, audit, store,
containers, network) and forms (accounts, certs). Lumbre covers the forms better
than the tables.

## 5. Design and theming

- Lumbre is **styled**, not headless in v1. Its visual direction is close to the
  panel (technical, neutral, dark/light, radius 10), but not identical.
- Adopting it as-is changes the official panel's look. Preserving the current
  design means overriding `--lm-*` tokens and `::part()`s per component, or
  accepting a visual migration.
- The panel today uses global CSS classes and variables (`--bg`, `--panel`,
  `--accent`, `--danger`) on vanilla DOM. Lumbre uses shadow DOM and its own
  tokens; the bridge is a token mapping, not a CSS copy.
- A **headless** component layer would fit the declarative renderer better; it
  is explicitly out of scope for Lumbre v1. This is the main architectural
  mismatch.

## 6. Technical integration

- Lit 3 custom elements can be used from the panel's vanilla TypeScript without
  a framework: import the element, set properties, listen to events.
- SSR and the router are unnecessary for the panel shell; they add no cost if
  tree-shaken.
- The Custom Elements Manifest is an advantage: it can feed our XML schema
  (component attributes and events) and documentation.
- Bundle size and shadow DOM cost must be measured; the panel currently ships
  small vanilla modules.
- License is MIT and compatible. Third-party notices must be carried.

## 7. Maturity and risk

- **Version 0.0.0**, private, not published; the npm placeholder is staged.
- Five days old, single maintainer (the project owner), API not frozen.
- Phase 4 components (including the table) are not implemented.
- v1 success criteria include 10 components in beta, two pilot apps, axe 0,
  keyboard 100% and a frozen API; no date.
- Rapid development is a positive signal, but it also means churn.
- For an official panel, depending on a pre-1.0 private library couples the
  release cadence of two projects.

## 8. Adoption checklist

Adopt Lumbre behind the adapter only when all of these hold:

1. `lm-table` exists, is stable, and has the responsive recipe the panel needs.
2. `FormFieldController` / form field API is stable and documented.
3. The package is published (`0.x` with a deprecation policy) or vendored with a
   pinned commit.
4. Theming can reproduce the panel's dark tokens without per-component forks;
   a visual diff of the shell is acceptable or planned.
5. axe 0, keyboard coverage, SSR and browser tests are green in CI.
6. Bundle size meets the panel budget.
7. The XML renderer can map every v1 primitive to a Lumbre element without
   losing semantics.

## 9. Options

| Option | Verdict |
| --- | --- |
| **A. Adopt Lumbre now as the Web base** | Rejected: no table, no stable form API, no headless layer, 0.0.0, visual migration |
| **B. Wait for Lumbre v1 before continuing** | Rejected as a global block: v1 is phase 5, the spike would stall, and v1 is still styled |
| **C. Adapter now, adopt Lumbre later (recommended)** | Keeps the spike moving; the Web renderer targets a widget interface; Lumbre can replace the implementation when the checklist passes |
| D. Use Lumbre only for a future panel redesign | Viable, separate decision; does not affect the declarative renderer |

## 10. Consequence for the spike

Add one explicit boundary to the renderer plan:

```text
semantic tree → WidgetAdapter → { panel components now | Lumbre later }
```

- The adapter exposes the v1 primitives (`button`, `field`, `table`, `dialog`,
  `tabs`, `toast`, layout) and nothing else.
- The first Web adapter uses the current panel classes and tokens, preserving
  the official design.
- A second adapter for Lumbre is a separate PR after the checklist passes.
- The TUI adapter is unrelated and stays OpenTUI.

This also answers the waiting question: **do not wait for Lumbre v1 to design or
build the renderer boundary**. Wait only to choose the *implementation* of the
Web adapter, and only if the checklist passes before that PR starts.

## 11. Open questions

- Is Lumbre intended to become the company-wide design system, including the
  official panel? If yes, the visual migration is a product decision, not a
  technical one.
- Will Lumbre ship a headless layer after v1? That would change the fit
  substantially.
- Who owns the token mapping between `--lm-*` and the panel tokens?
- Is vendoring acceptable while Lumbre is private and unpublished?
