// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within, waitFor } from "@testing-library/react";
import AssetActions, { type AssetActionsProps } from "./AssetActions";
import type { AssetFindings, ReviewIssue } from "../utils/reviewIssues";

/**
 * The inspector header's actions panel (Karthik, round 61, answers 1 to 3):
 * one trigger, a panel holding the split button "Open in {editor}", Link to…
 * and Copy path, and the cap's old ⋮ menu beside it with its items kept.
 *
 * happy-dom lays nothing out, so where the panel hangs, the split button's
 * hairline and the editor icons' size are NOT claimed here; they need a frame
 * from the running app.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const EDITORS = [
  { name: "Cursor", bundleId: "com.todesktop.230313mzl4w4u92", path: "/Applications/Cursor.app" },
  { name: "Visual Studio Code", bundleId: "com.microsoft.VSCode", path: "/Applications/Visual Studio Code.app" },
  { name: "Zed", bundleId: "dev.zed.Zed", path: "/Applications/Zed.app" },
];

const ISSUE = { id: "i1", problem: "Target missing" } as unknown as ReviewIssue;
const NO_FINDINGS: AssetFindings = { issues: [], count: 0, severity: "warning" };
const ONE_FINDING: AssetFindings = { issues: [ISSUE], count: 1, severity: "warning" };

function renderActions(over: Partial<AssetActionsProps> = {}) {
  const callbacks = {
    onOpenInEditor: vi.fn(),
    onOpenWith: vi.fn(),
    onPickEditor: vi.fn(),
    onLink: vi.fn(),
    onCopyPath: vi.fn(),
    onReveal: vi.fn(),
    onReview: vi.fn(),
  };
  render(<AssetActions chosenEditor="Zed" findings={NO_FINDINGS} {...callbacks} {...over} />);
  return callbacks;
}

async function openPanel() {
  fireEvent.click(screen.getByRole("button", { name: "Actions" }));
  return screen.findByRole("dialog");
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => Promise.resolve(cmd === "detect_editors" ? EDITORS : null));
});
afterEach(cleanup);

describe("AssetActions: the trigger", () => {
  it("draws the Actions trigger, then the ⋮ menu beside it", () => {
    renderActions();
    const names = screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(names).toEqual(["Actions", "More actions"]);
  });

  it("keeps the ⋮'s icon weight: 16px at factor 1.2 (the pin that moved with it from InspectorCap)", () => {
    renderActions();
    expect(screen.getByRole("button", { name: "More actions" }).querySelector("svg")?.getAttribute("width")).toBe("19.2");
  });

  it("draws nothing when no row applies: a server with no path, nothing to link", () => {
    const { container } = render(<AssetActions findings={NO_FINDINGS} onReview={vi.fn()} />);
    expect(container.innerHTML).toBe("");
  });

  it("draws no trigger when only the ⋮ menu has content (Reveal alone)", () => {
    renderActions({ onOpenInEditor: undefined, onLink: undefined, onCopyPath: undefined });
    expect(screen.queryByRole("button", { name: "Actions" })).toBeNull();
    expect(screen.getByRole("button", { name: "More actions" })).toBeTruthy();
  });
});

describe("AssetActions: the panel", () => {
  it("holds the split button, then Link to…, then Copy path, and no Reveal row", async () => {
    renderActions();
    const panel = await openPanel();
    const labels = within(panel)
      .getAllByRole("button")
      .map((b) => b.getAttribute("aria-label") ?? b.textContent?.trim());
    expect(labels).toEqual(["Open in Zed", "Choose an editor", "Link to…", "Copy path"]);
    expect(within(panel).queryByText(/Reveal/)).toBeNull();
  });

  it("the primary opens in the remembered editor and closes the panel", async () => {
    const cb = renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Open in Zed" }));
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
    expect(cb.onOpenWith).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("names the primary Open with… before an editor is chosen, and it still calls onOpenInEditor", async () => {
    const cb = renderActions({ chosenEditor: null });
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Open with…" }));
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
  });

  it("Link to… and Copy path call their own handlers and nothing else", async () => {
    const cb = renderActions();
    let panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Link to…" }));
    expect(cb.onLink).toHaveBeenCalledTimes(1);
    expect(cb.onCopyPath).not.toHaveBeenCalled();
    panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Copy path" }));
    expect(cb.onCopyPath).toHaveBeenCalledTimes(1);
    expect(cb.onLink).toHaveBeenCalledTimes(1);
  });

  it("drops the rows whose handler is absent (no Link to… for a subagent)", async () => {
    renderActions({ onLink: undefined });
    const panel = await openPanel();
    expect(within(panel).queryByRole("button", { name: "Link to…" })).toBeNull();
    expect(within(panel).getByRole("button", { name: "Copy path" })).toBeTruthy();
  });
});

describe("AssetActions: the chevron's editor list", () => {
  it("lists every detected editor in order with Finder last, asked of the backend on open", async () => {
    renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    const list = await within(panel).findByRole("menu", { name: "Open in" });
    await waitFor(() =>
      expect(within(list).getAllByRole("menuitem").map((i) => i.textContent?.replace("⌘O", ""))).toEqual([
        "Cursor",
        "Visual Studio Code",
        "Zed",
        "Finder",
      ])
    );
    expect(invoke).toHaveBeenCalledWith("detect_editors", undefined);
  });

  it("shows ⌘O on the remembered editor's row only", async () => {
    renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    const list = await within(panel).findByRole("menu", { name: "Open in" });
    await within(list).findByText("Zed");
    const hinted = within(list).getAllByRole("menuitem").filter((i) => i.textContent?.includes("⌘O"));
    expect(hinted.map((i) => i.textContent?.replace("⌘O", ""))).toEqual(["Zed"]);
    expect(hinted[0].querySelector("span.text-ink-3")?.textContent).toBe("⌘O");
  });

  it("picking an editor opens with it and remembers it: onOpenWith(name), not onOpenInEditor", async () => {
    const cb = renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    fireEvent.click(await within(panel).findByRole("menuitem", { name: /Cursor/ }));
    expect(cb.onOpenWith).toHaveBeenCalledWith("Cursor");
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("Finder reveals, and is not an editor to remember", async () => {
    const cb = renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    fireEvent.click(await within(panel).findByRole("menuitem", { name: /Finder/ }));
    expect(cb.onReveal).toHaveBeenCalledTimes(1);
    expect(cb.onOpenWith).not.toHaveBeenCalled();
  });

  it("lists only Finder when the backend answers no editors, and survives a rejected detect", async () => {
    invoke.mockImplementation(() => Promise.reject(new Error("no")));
    renderActions();
    const panel = await openPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    const list = await within(panel).findByRole("menu", { name: "Open in" });
    expect(within(list).getAllByRole("menuitem").map((i) => i.textContent)).toEqual(["Finder"]);
  });
});

describe("AssetActions: editor marks", () => {
  it("draws the brand mark for an editor the sprite knows, and the pencil for one it does not", async () => {
    invoke.mockImplementation((cmd: string) =>
      Promise.resolve(
        cmd === "detect_editors"
          ? [
              { name: "Cursor", bundleId: "c", path: "/c" },
              { name: "BBEdit", bundleId: "b", path: "/b" },
            ]
          : null
      )
    );
    renderActions({ chosenEditor: "Cursor" });
    const panel = await openPanel();
    // The primary leads with the remembered editor's mark.
    expect(within(panel).getByRole("button", { name: "Open in Cursor" }).querySelector("[data-brand]")?.getAttribute("data-brand")).toBe("cursor");
    fireEvent.click(within(panel).getByRole("button", { name: "Choose an editor" }));
    const cursor = await within(panel).findByRole("menuitem", { name: /Cursor/ });
    expect(cursor.querySelector("[data-brand]")?.getAttribute("data-brand")).toBe("cursor");
    const bbedit = within(panel).getByRole("menuitem", { name: /BBEdit/ });
    expect(bbedit.querySelector("[data-brand]")).toBeNull();
    expect(bbedit.querySelector("svg")).toBeTruthy();
  });
});

describe("AssetActions: the ⋮ menu keeps its items", () => {
  async function openMenu() {
    fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    return screen.findByRole("menu", { name: "More actions" });
  }

  it("lists Link to…, Copy path, Reveal in Finder and Open with Zed", async () => {
    renderActions();
    const menu = await openMenu();
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent)).toEqual([
      "Link to…",
      "Copy path",
      "Reveal in Finder",
      "Open with Zed",
    ]);
  });

  it("each item calls its own handler", async () => {
    const cb = renderActions();
    for (const [name, handler] of [
      ["Link to…", cb.onLink],
      ["Copy path", cb.onCopyPath],
      ["Reveal in Finder", cb.onReveal],
      ["Open with Zed", cb.onOpenInEditor],
    ] as const) {
      const menu = await openMenu();
      fireEvent.click(within(menu).getByRole("menuitem", { name }));
      expect(handler).toHaveBeenCalledTimes(1);
    }
  });

  it("offers Open with… while no editor is chosen", async () => {
    renderActions({ chosenEditor: null });
    const menu = await openMenu();
    expect(within(menu).getByRole("menuitem", { name: "Open with…" })).toBeTruthy();
  });

  it("holding Option routes the menu's open item to the picker; releasing returns it", async () => {
    const cb = renderActions();
    fireEvent.keyDown(window, { key: "Alt", altKey: true });
    let menu = await openMenu();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Open with…" }));
    expect(cb.onPickEditor).toHaveBeenCalledTimes(1);
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
    fireEvent.keyUp(window, { key: "Alt", altKey: false });
    menu = await openMenu();
    expect(within(menu).getByRole("menuitem", { name: "Open with Zed" })).toBeTruthy();
  });

  it("carries Needs review · n when the asset has findings, and it routes to the first issue", async () => {
    const cb = renderActions({ findings: ONE_FINDING });
    const menu = await openMenu();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Needs review · 1" }));
    expect(cb.onReview).toHaveBeenCalledTimes(1);
    expect(cb.onReview).toHaveBeenCalledWith(ISSUE);
  });

  it("a findings-free asset has no Needs review item", async () => {
    renderActions();
    const menu = await openMenu();
    expect(within(menu).queryByRole("menuitem", { name: /Needs review/ })).toBeNull();
  });
});

describe("AssetActions: ⌘O", () => {
  it("opens in the remembered editor", () => {
    const cb = renderActions();
    const e = new KeyboardEvent("keydown", { key: "o", metaKey: true, bubbles: true, cancelable: true });
    window.dispatchEvent(e);
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
    expect(e.defaultPrevented).toBe(true);
  });

  it("leaves a ⌘O typed in a text field alone", () => {
    const cb = renderActions();
    const input = document.createElement("input");
    document.body.appendChild(input);
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "o", metaKey: true, bubbles: true }));
    input.remove();
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
  });

  it("ignores ⌘⇧O, ⌘⌥O and a bare o", () => {
    const cb = renderActions();
    for (const init of [
      { key: "o", metaKey: true, shiftKey: true },
      { key: "o", metaKey: true, altKey: true },
      { key: "o" },
    ]) {
      window.dispatchEvent(new KeyboardEvent("keydown", { ...init, bubbles: true }));
    }
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
  });

  it("is not bound once the actions are gone (no asset with a path selected)", () => {
    const cb = renderActions();
    cleanup();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "o", metaKey: true, bubbles: true }));
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
  });

  it("is not bound for an asset with nothing to open: the key is left to the window", () => {
    renderActions({ onOpenInEditor: undefined });
    const e = new KeyboardEvent("keydown", { key: "o", metaKey: true, bubbles: true, cancelable: true });
    window.dispatchEvent(e);
    expect(e.defaultPrevented).toBe(false);
  });
});

/**
 * The header's actions, reworked (Karthik, page feedback 2026-12-02): the pencil
 * popover is gone. The editor split button (the remembered editor's mark, then a
 * chevron that lists every detected editor and Finder, as in T3 Code) sits where
 * the popover trigger was; the ⋮ holds everything else, with Update first when gh
 * lists one. happy-dom lays nothing out, so the 384 fit and the chevron's
 * alignment are NOT claimed here; they need a frame from the running app.
 */
describe("AssetActions: the split button, in the header group", () => {
  const chevron = () => screen.getByRole("button", { name: "Choose an editor" });
  async function openList() {
    fireEvent.click(chevron());
    return screen.findByRole("menu", { name: "Open in" });
  }

  it("draws the split button, then the ⋮, and no pencil popover", () => {
    renderActions();
    const names = screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(names).toEqual(["Open in Zed", "Choose an editor", "More actions"]);
    expect(screen.queryByRole("button", { name: "Actions" })).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("the main button opens in the remembered editor and says so in its title", () => {
    const cb = renderActions();
    const main = screen.getByRole("button", { name: "Open in Zed" });
    expect(main.getAttribute("title")).toBe("Open in Zed");
    fireEvent.click(main);
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
    expect(cb.onOpenWith).not.toHaveBeenCalled();
    expect(cb.onPickEditor).not.toHaveBeenCalled();
  });

  it("is named Open with… before an editor is chosen, and still calls onOpenInEditor", () => {
    const cb = renderActions({ chosenEditor: null });
    fireEvent.click(screen.getByRole("button", { name: "Open with…" }));
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
  });

  it("an Option-click on the main button reaches the one-off picker instead", () => {
    const cb = renderActions();
    fireEvent.click(screen.getByRole("button", { name: "Open in Zed" }), { altKey: true });
    expect(cb.onPickEditor).toHaveBeenCalledTimes(1);
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
  });

  it("an Option-click with no picker wired still opens in the remembered editor", () => {
    const cb = renderActions({ onPickEditor: undefined });
    fireEvent.click(screen.getByRole("button", { name: "Open in Zed" }), { altKey: true });
    expect(cb.onOpenInEditor).toHaveBeenCalledTimes(1);
  });

  it("the chevron lists every detected editor in order, Finder last, asked of the backend on open", async () => {
    renderActions();
    expect(invoke).not.toHaveBeenCalledWith("detect_editors", undefined);
    const list = await openList();
    await waitFor(() =>
      expect(within(list).getAllByRole("menuitem").map((i) => i.textContent?.replace("⌘O", ""))).toEqual([
        "Cursor",
        "Visual Studio Code",
        "Zed",
        "Finder",
      ])
    );
    expect(invoke).toHaveBeenCalledWith("detect_editors", undefined);
  });

  it("shows ⌘O on the remembered editor's row only", async () => {
    renderActions();
    const list = await openList();
    await within(list).findByText("Zed");
    const hinted = within(list).getAllByRole("menuitem").filter((i) => i.textContent?.includes("⌘O"));
    expect(hinted.map((i) => i.textContent?.replace("⌘O", ""))).toEqual(["Zed"]);
    expect(hinted[0].querySelector("span.text-ink-3")?.textContent).toBe("⌘O");
  });

  it("picking an editor opens with it and remembers it: onOpenWith(name), not onOpenInEditor", async () => {
    const cb = renderActions();
    await openList();
    fireEvent.click(await screen.findByRole("menuitem", { name: /Cursor/ }));
    expect(cb.onOpenWith).toHaveBeenCalledWith("Cursor");
    expect(cb.onOpenInEditor).not.toHaveBeenCalled();
  });

  it("Finder reveals, and is not an editor to remember", async () => {
    const cb = renderActions();
    await openList();
    fireEvent.click(await screen.findByRole("menuitem", { name: /Finder/ }));
    expect(cb.onReveal).toHaveBeenCalledTimes(1);
    expect(cb.onOpenWith).not.toHaveBeenCalled();
  });

  it("lists only Finder when the backend answers no editors, and survives a rejected detect", async () => {
    invoke.mockImplementation(() => Promise.reject(new Error("no")));
    renderActions();
    const list = await openList();
    expect(within(list).getAllByRole("menuitem").map((i) => i.textContent)).toEqual(["Finder"]);
  });

  it("draws the brand mark where the sprite knows the editor, the pencil where it does not", async () => {
    invoke.mockImplementation((cmd: string) =>
      Promise.resolve(
        cmd === "detect_editors"
          ? [
              { name: "Cursor", bundleId: "c", path: "/c" },
              { name: "BBEdit", bundleId: "b", path: "/b" },
            ]
          : null
      )
    );
    renderActions({ chosenEditor: "Cursor" });
    expect(screen.getByRole("button", { name: "Open in Cursor" }).querySelector("[data-brand]")?.getAttribute("data-brand")).toBe("cursor");
    await openList();
    const cursor = await screen.findByRole("menuitem", { name: /Cursor/ });
    expect(cursor.querySelector("[data-brand]")?.getAttribute("data-brand")).toBe("cursor");
    const bbedit = screen.getByRole("menuitem", { name: /BBEdit/ });
    expect(bbedit.querySelector("[data-brand]")).toBeNull();
    expect(bbedit.querySelector("svg")).toBeTruthy();
  });

  it("draws no split button for an asset with nothing to open (the ⋮ stays for Reveal)", () => {
    renderActions({ onOpenInEditor: undefined, onLink: undefined, onCopyPath: undefined });
    expect(screen.queryByRole("button", { name: "Choose an editor" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Open (in|with)/ })).toBeNull();
    expect(screen.getByRole("button", { name: "More actions" })).toBeTruthy();
  });
});

describe("AssetActions: the ⋮ menu, reworked", () => {
  async function openMenu() {
    fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    return screen.findByRole("menu", { name: "More actions" });
  }
  const labels = (menu: HTMLElement) => within(menu).getAllByRole("menuitem").map((i) => i.textContent);

  it("holds Update, Link to…, Copy path and Reveal in Finder, in that order, and no Open with", async () => {
    renderActions({ onUpdate: vi.fn() });
    expect(labels(await openMenu())).toEqual(["Update", "Link to…", "Copy path", "Reveal in Finder"]);
  });

  it("puts Needs review · n between Link to… and Copy path", async () => {
    renderActions({ onUpdate: vi.fn(), findings: ONE_FINDING });
    expect(labels(await openMenu())).toEqual([
      "Update",
      "Link to…",
      "Needs review · 1",
      "Copy path",
      "Reveal in Finder",
    ]);
  });

  it("has no Open with item even before an editor is chosen: the split button owns it", async () => {
    renderActions({ chosenEditor: null });
    expect(labels(await openMenu())).toEqual(["Link to…", "Copy path", "Reveal in Finder"]);
  });

  it("has no Update item when gh lists no update for the asset", async () => {
    renderActions();
    expect(within(await openMenu()).queryByRole("menuitem", { name: "Update" })).toBeNull();
  });

  it("Update calls the update handler and nothing else", async () => {
    const onUpdate = vi.fn();
    const cb = renderActions({ onUpdate });
    fireEvent.click(within(await openMenu()).getByRole("menuitem", { name: "Update" }));
    expect(onUpdate).toHaveBeenCalledTimes(1);
    expect(cb.onLink).not.toHaveBeenCalled();
    expect(cb.onCopyPath).not.toHaveBeenCalled();
  });

  it("holds Update while an update or another gh write runs", async () => {
    const onUpdate = vi.fn();
    renderActions({ onUpdate, updatePending: true });
    const item = within(await openMenu()).getByRole("menuitem", { name: "Update" });
    expect(item.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(item);
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it("each remaining item calls its own handler", async () => {
    const cb = renderActions();
    for (const [name, handler] of [
      ["Link to…", cb.onLink],
      ["Copy path", cb.onCopyPath],
      ["Reveal in Finder", cb.onReveal],
    ] as const) {
      fireEvent.click(within(await openMenu()).getByRole("menuitem", { name }));
      expect(handler).toHaveBeenCalledTimes(1);
    }
  });

  it("an asset whose only action is Update still draws the ⋮", () => {
    render(<AssetActions findings={NO_FINDINGS} onReview={vi.fn()} onUpdate={vi.fn()} />);
    expect(screen.getByRole("button", { name: "More actions" })).toBeTruthy();
  });
});
