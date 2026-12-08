// The semantic tree of a declarative UI document (§32). The parser is the only
// place that knows XML; renderers consume this tree.

export type UiColumn = {
  field: string;
  label: string;
};

export type UiTable = {
  kind: "table";
  columns: UiColumn[];
  rows: string[][];
};

export type UiText = {
  kind: "text";
  value: string;
};

export type UiNode = UiText | UiTable;

export type UiView = {
  id: string;
  title: string;
  children: UiNode[];
};

export type UiDocument = {
  views: UiView[];
};
