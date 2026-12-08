// XML → semantic tree. This slice supports the primitives needed by the spike:
// views, text and a static table. Operation bindings and expressions arrive in
// later phases.

import type { UiColumn, UiDocument, UiNode, UiTable, UiText, UiView } from "./types";

const XML_NS = "application/xml";

function localName(element: Element): string {
  return element.localName;
}

function children(element: Element, name: string): Element[] {
  return [...element.children].filter((child) => localName(child) === name);
}

function textOf(element: Element): string {
  return (element.getAttribute("value") ?? element.textContent ?? "").trim();
}

function parseTable(element: Element): UiTable {
  const columns: UiColumn[] = children(element, "column").map((column) => ({
    field: column.getAttribute("field") ?? "",
    label: column.getAttribute("label") ?? column.getAttribute("field") ?? "",
  }));
  const rows = children(element, "row").map((row) => ({
    cells: children(row, "cell").map((cell) => (cell.textContent ?? "").trim()),
    path: row.getAttribute("path") ?? undefined,
  }));
  return { kind: "table", columns, rows };
}

function parseNode(element: Element): UiNode | null {
  switch (localName(element)) {
    case "text":
      return { kind: "text", value: textOf(element) };
    case "table":
      return parseTable(element);
    default:
      return null;
  }
}

function parseView(element: Element): UiView {
  const id = element.getAttribute("id") ?? "";
  if (!id) throw new Error("a ui:view needs an id");
  return {
    id,
    title: element.getAttribute("title") ?? id,
    children: [...element.children]
      .map(parseNode)
      .filter((node): node is UiNode => node !== null),
  };
}

export function parseUi(xml: string): UiDocument {
  const document = new DOMParser().parseFromString(xml, XML_NS);
  const failure = document.querySelector("parsererror");
  if (failure) {
    throw new Error(`the UI document is not well-formed XML: ${failure.textContent ?? ""}`);
  }
  const root = document.documentElement;
  if (localName(root) !== "views") {
    throw new Error("the UI document must have a views root");
  }
  if (root.getAttribute("schema") !== "1") {
    throw new Error('the UI document must declare schema="1"');
  }
  const views = children(root, "view").map(parseView);
  if (views.length === 0) {
    throw new Error("the UI document has no views");
  }
  return { views };
}

export const demoXml = `<?xml version="1.0" encoding="UTF-8"?>
<ui:views xmlns:ui="https://anthracite.dev/ui/1" schema="1">
  <ui:view id="files" title="Files">
    <ui:text value="A declarative view rendered by the panel shell. The XML is the contract; the renderer maps it to the panel tokens."/>
    <ui:table>
      <ui:column field="name" label="Name"/>
      <ui:column field="mode" label="Mode"/>
      <ui:column field="size" label="Size"/>
      <ui:row><ui:cell>manifest.toml</ui:cell><ui:cell>-rw-------</ui:cell><ui:cell>412 B</ui:cell></ui:row>
      <ui:row><ui:cell>wit/app.wit</ui:cell><ui:cell>-rw-------</ui:cell><ui:cell>1.2 KiB</ui:cell></ui:row>
      <ui:row><ui:cell>wasm/app.wasm</ui:cell><ui:cell>-rw-------</ui:cell><ui:cell>18.4 KiB</ui:cell></ui:row>
    </ui:table>
  </ui:view>
</ui:views>`;
