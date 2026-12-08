// Dev-only preview of the declarative renderer. Enabled with `?ui=spike`; it
// mounts over the shell and never touches navigation, apps or the composition.
// The data comes from the demo host emulator, so the preview needs no host
// permissions and reads the same fixture the official demo renders.

import { button, element } from "@anth-panel/panel";

import { fetchFsDocument, parentPath } from "./apps";
import { demoXml, parseUi } from "./parse";
import { renderUi } from "./render";

export function mountUiSpike(): void {
  const overlay = element("div", "ui-spike");
  overlay.dataset.testid = "ui-spike";

  const header = element("header", "ui-spike-head");
  const title = element("div", "ui-spike-title");
  title.append(
    element("strong", "", "Declarative UI preview"),
    element("span", "muted", "spike · live data from the demo host emulator"),
  );
  const close = button("ghost", "Close");
  close.addEventListener("click", () => overlay.remove());
  header.append(title, close);

  const controls = element("div", "ui-spike-controls");
  const pathLabel = element("code", "ui-spike-path", "/");
  const up = button("ghost", "Up");
  const refresh = button("ghost", "Refresh");
  controls.append(pathLabel, up, refresh);

  const body = element("div", "ui-spike-body");

  let current = "/";
  let request = 0;

  const load = async (path: string): Promise<void> => {
    const id = (request += 1);
    body.replaceChildren(element("p", "ui-text", `Reading ${path}…`));
    try {
      const tree = await fetchFsDocument(path);
      if (id !== request) return;
      current = path;
      pathLabel.textContent = path;
      renderUi(tree, body, { onRow: (next) => void load(next) });
    } catch (error) {
      if (id !== request) return;
      const message = error instanceof Error ? error.message : String(error);
      const box = element("div", "ui-error", message);
      box.append(
        element(
          "p",
          "ui-text",
          "The demo app is not composed; showing the static document instead.",
        ),
      );
      body.replaceChildren(box);
      try {
        renderUi(parseUi(demoXml), body);
      } catch {
        // The static document is the fallback of the fallback; nothing else to do.
      }
    }
  };

  up.addEventListener("click", () => {
    if (current !== "/") void load(parentPath(current));
  });
  refresh.addEventListener("click", () => void load(current));

  overlay.append(header, controls, body);
  document.body.append(overlay);
  void load(current);
}
