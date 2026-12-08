// Semantic tree → DOM. The spike reuses the panel tokens and classes; it does
// not introduce author CSS. A later phase maps the same tree to the TUI.

import { element } from "@anth-panel/panel";

import type { UiDocument, UiTable, UiText, UiView } from "./types";

function renderText(node: UiText): HTMLElement {
  return element("p", "ui-text", node.value);
}

function renderTable(node: UiTable): HTMLElement {
  const table = element("table", "ui-table");
  const head = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const column of node.columns) {
    headRow.append(element("th", "", column.label || column.field));
  }
  head.append(headRow);
  table.append(head);

  const body = document.createElement("tbody");
  if (node.rows.length === 0) {
    const row = document.createElement("tr");
    const cell = element("td", "ui-empty", "No rows; data binding is a later phase.");
    cell.colSpan = Math.max(node.columns.length, 1);
    row.append(cell);
    body.append(row);
  } else {
    for (const values of node.rows) {
      const row = document.createElement("tr");
      for (let index = 0; index < node.columns.length; index += 1) {
        row.append(element("td", "", values[index] ?? ""));
      }
      body.append(row);
    }
  }
  table.append(body);
  return table;
}

function renderView(view: UiView): HTMLElement {
  const section = element("section", "ui-view");
  section.dataset.viewId = view.id;
  section.append(element("h2", "ui-view-title", view.title));
  for (const node of view.children) {
    section.append(node.kind === "text" ? renderText(node) : renderTable(node));
  }
  return section;
}

export function renderUi(documentTree: UiDocument, root: HTMLElement): void {
  root.replaceChildren(...documentTree.views.map(renderView));
}
