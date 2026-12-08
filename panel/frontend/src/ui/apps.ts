// The bridge between a demo app route and the semantic tree. It reads the
// fixture the host emulator serves and shapes it like a declarative view; the
// renderer (and later the TUI) never sees the transport.

import type { UiDocument, UiRow } from "./types";

export type FsEntry = {
  name: string;
  kind: string;
  size: number;
};

export type FsListing = {
  entries: FsEntry[];
};

/** The demo bundle; the emulator answers from a fixture, not the real host. */
export const demoApp = "org.anthracite.fs";

export function parentPath(path: string): string {
  const trimmed = path.replace(/\/+$/, "");
  const cut = trimmed.lastIndexOf("/");
  return cut <= 0 ? "/" : trimmed.slice(0, cut);
}

export function joinPath(base: string, name: string): string {
  return base === "/" ? `/${name}` : `${base}/${name}`;
}

export function formatSize(size: number): string {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KiB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MiB`;
}

export function fsDocument(path: string, entries: FsEntry[]): UiDocument {
  const rows: UiRow[] = entries.map((entry) => {
    const cells = [
      entry.name,
      entry.kind === "dir" ? "folder" : entry.kind,
      entry.kind === "dir" ? "—" : formatSize(entry.size),
    ];
    return entry.kind === "dir"
      ? { cells, path: joinPath(path, entry.name) }
      : { cells };
  });
  return {
    views: [
      {
        id: "files",
        title: `Files — ${path}`,
        children: [
          {
            kind: "text",
            value:
              "Live listing from the demo host emulator. Directories open on click; the folder tree is the same semantic table the TUI will render.",
          },
          {
            kind: "table",
            columns: [
              { field: "name", label: "Name" },
              { field: "kind", label: "Kind" },
              { field: "size", label: "Size" },
            ],
            rows,
          },
        ],
      },
    ],
  };
}

export async function fetchFsDocument(path: string): Promise<UiDocument> {
  const response = await fetch(
    `/api/apps/${demoApp}/files?path=${encodeURIComponent(path)}`,
    { headers: { accept: "application/json" } },
  );
  if (!response.ok) {
    throw new Error(`the engine answered ${response.status} for ${path}`);
  }
  const listing = (await response.json()) as FsListing;
  return fsDocument(path, listing.entries ?? []);
}
