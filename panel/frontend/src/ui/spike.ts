// Dev-only preview of the declarative renderer. Enabled with `?ui=spike`; it
// mounts over the shell and never touches navigation, apps or the composition.

import { element } from "@anth-panel/panel";

import { demoXml, parseUi } from "./parse";
import { renderUi } from "./render";

export function mountUiSpike(): void {
  const overlay = element("div", "ui-spike");
  overlay.dataset.testid = "ui-spike";

  const header = element("header", "ui-spike-head");
  const title = element("div", "ui-spike-title");
  title.append(
    element("strong", "", "Declarative UI preview"),
    element("span", "muted", "spike · static table · no engine binding"),
  );
  const close = element("button", "ghost", "Close");
  close.type = "button";
  close.addEventListener("click", () => overlay.remove());
  header.append(title, close);

  const body = element("div", "ui-spike-body");
  try {
    renderUi(parseUi(demoXml), body);
  } catch (error) {
    body.append(
      element(
        "div",
        "ui-error",
        error instanceof Error ? error.message : String(error),
      ),
    );
  }

  overlay.append(header, body);
  document.body.append(overlay);
}
