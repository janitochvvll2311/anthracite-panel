// Semantic tree → DOM. The spike reuses the panel tokens and classes; it does
// not introduce author CSS. A later phase maps the same tree to the TUI.

import { element } from "@anth-panel/panel";

import type { UiDocument, UiRow, UiTable, UiText, UiView } from "./types";

export type UiRenderOptions = {
  /** Invoked when a row carries a semantic destination. */
  onRow?: (path: string) => void;
};

function renderText(node: UiText): HTMLElement {
  return element("p", "ui-text", node.value);
}

function renderRow(row: UiRow, columns: number, options: UiRenderOptions): HTMLTableRowElement {
  const node = document.createElement("tr");
  for (let index = 0; index < columns; index += 1) {
    node.append(element("td", "", row.cells[index] ?? ""));
  }
  const target = row.path;
  const open = options.onRow;
  if (target && open) {
    node.classList.add("ui-row-link");
    node.tabIndex = 0;
    const activate = (): void => open(target);
    node.addEventListener("click", activate);
    node.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate();
      }
    });
  }
  return node;
}

function renderTable(node: UiTable, options: UiRenderOptions): HTMLElement {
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
    const cell = element("td", "ui-empty", "This folder is empty.");
    cell.colSpan = Math.max(node.columns.length, 1);
    row.append(cell);
    body.append(row);
  } else {
    for (const values of node.rows) {
      body.append(renderRow(values, node.columns.length, options));
    }
  }
  table.append(body);
  return table;
}

function renderView(view: UiView, options: UiRenderOptions): HTMLElement {
  const section = element("section", "ui-view");
  section.dataset.viewId = view.id;
  section.append(element("h2", "ui-view-title", view.title));
  for (const node of view.children) {
    section.append(
      node.kind === "text" ? renderText(node) : renderTable(node, options),
    );
  }
  return section;
}

export function renderUi(
  documentTree: UiDocument,
  root: HTMLElement,
  options: UiRenderOptions = {},
): void {
  root.replaceChildren(...documentTree.views.map((view) => renderView(view, options)));
}
