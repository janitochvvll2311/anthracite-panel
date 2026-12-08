import { describe, expect, test } from "bun:test";

import { formatSize, fsDocument, joinPath, parentPath } from "./apps";

describe("paths", () => {
  test("the parent of the root is the root", () => {
    expect(parentPath("/")).toBe("/");
    expect(parentPath("/home")).toBe("/");
    expect(parentPath("/home/operator")).toBe("/home");
    expect(parentPath("/home/operator/")).toBe("/home");
  });

  test("joining keeps a single slash", () => {
    expect(joinPath("/", "etc")).toBe("/etc");
    expect(joinPath("/home", "operator")).toBe("/home/operator");
  });
});

describe("sizes", () => {
  test("bytes, kibibytes and mebibytes", () => {
    expect(formatSize(0)).toBe("0 B");
    expect(formatSize(1023)).toBe("1023 B");
    expect(formatSize(1536)).toBe("1.5 KiB");
    expect(formatSize(2 * 1024 * 1024)).toBe("2.0 MiB");
  });
});

describe("the files document", () => {
  test("directories navigate and files do not", () => {
    const document = fsDocument("/", [
      { name: "etc", kind: "dir", size: 0 },
      { name: "notes.txt", kind: "file", size: 12 },
    ]);
    const table = document.views[0]?.children[1];
    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") throw new Error("expected a table");
    expect(table.rows[0]?.cells).toEqual(["etc", "folder", "—"]);
    expect(table.rows[0]?.path).toBe("/etc");
    expect(table.rows[1]?.cells).toEqual(["notes.txt", "file", "12 B"]);
    expect(table.rows[1]?.path).toBeUndefined();
  });
});
