// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import PasteBox from "./PasteBox";
import { PASTE_REFUSAL_CODES, PASTE_LIMIT_BYTES } from "../utils/pasteServer";
import { PASTE_REFUSAL_LINES } from "../utils/addScreenCopy";
import { ADD_LINES } from "../utils/switchCopy";
import type { RegistryApi } from "./RegistrySearch";
import type { NewServer } from "../types/newServer";

/**
 * The paste box (docs/plans/2026-12-01-add-server-redesign.md, 7.1, 7.3 states 1 and 9, 7.4): one text box, three
 * example chips, the Registry as a quiet second route, and the line for a paste Hanger will not read.
 */

afterEach(cleanup);

function renderBox(over: Partial<React.ComponentProps<typeof PasteBox>> = {}) {
  const onChange = vi.fn();
  const onReadNow = vi.fn();
  const onRegistryFill = vi.fn();
  const view = render(
    <PasteBox value="" refusal={null} onChange={onChange} onReadNow={onReadNow} onRegistryFill={onRegistryFill} {...over} />,
  );
  return { onChange, onReadNow, onRegistryFill, view };
}

const box = () => screen.getByLabelText("Paste a command, URL or JSON") as HTMLTextAreaElement;

describe("PasteBox, empty", () => {
  it("draws the label, the three chips, the caption and the Registry link", () => {
    renderBox();
    expect(box().value).toBe("");
    for (const chip of ["npx command", "Remote URL", "JSON from a README"]) expect(screen.getByRole("button", { name: chip })).toBeTruthy();
    expect(screen.getByText("Hanger reads it and fills in the rest.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Search the MCP Registry" })).toBeTruthy();
  });

  it("drops the caption once there is text, and says nothing for an empty paste", () => {
    renderBox({ value: "npx -y x", refusal: "empty" });
    expect(screen.queryByText("Hanger reads it and fills in the rest.")).toBeNull();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("a chip fills the box with a line that reads, and reads it at once", () => {
    const { onChange } = renderBox();
    fireEvent.click(screen.getByRole("button", { name: "npx command" }));
    expect(onChange).toHaveBeenCalledWith("npx -y @upstash/context7-mcp", "now");
    fireEvent.click(screen.getByRole("button", { name: "Remote URL" }));
    expect(onChange).toHaveBeenLastCalledWith("https://mcp.context7.com/mcp", "now");
    fireEvent.click(screen.getByRole("button", { name: "JSON from a README" }));
    expect(onChange.mock.calls[2][0]).toMatch(/^\{\n {2}"mcpServers"/);
  });
});

describe("PasteBox, typing and pasting", () => {
  it("reports typing as typing and a paste as a paste", () => {
    const { onChange } = renderBox();
    fireEvent.change(box(), { target: { value: "npx -y x" } });
    expect(onChange).toHaveBeenLastCalledWith("npx -y x", "type");
    fireEvent.paste(box(), { clipboardData: { getData: () => "https://x.example/mcp" } });
    fireEvent.change(box(), { target: { value: "https://x.example/mcp" } });
    expect(onChange).toHaveBeenLastCalledWith("https://x.example/mcp", "paste");
  });

  it("refuses a paste over the limit before it is stored, with the too-long line", () => {
    const { onChange } = renderBox();
    const big = "a".repeat(PASTE_LIMIT_BYTES + 1);
    const notPrevented = fireEvent.paste(box(), { clipboardData: { getData: () => big } });
    expect(notPrevented).toBe(false);
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByText(PASTE_REFUSAL_LINES.too_large!)).toBeTruthy();
  });

  it("refuses typed text over the limit the same way", () => {
    const { onChange } = renderBox();
    fireEvent.change(box(), { target: { value: "a".repeat(PASTE_LIMIT_BYTES + 1) } });
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByText(PASTE_REFUSAL_LINES.too_large!)).toBeTruthy();
  });
});

describe("PasteBox, keys", () => {
  it("Enter reads at once only when the text so far reads; otherwise it is a newline", () => {
    const { onReadNow } = renderBox({ value: "npx -y @x/y" });
    expect(fireEvent.keyDown(box(), { key: "Enter" })).toBe(false);
    expect(onReadNow).toHaveBeenCalledTimes(1);
    cleanup();
    const second = renderBox({ value: "{" });
    expect(fireEvent.keyDown(box(), { key: "Enter" })).toBe(true);
    expect(second.onReadNow).not.toHaveBeenCalled();
  });

  it("Shift+Enter is always a newline, and Command+Enter always reads", () => {
    const { onReadNow } = renderBox({ value: "npx -y @x/y" });
    expect(fireEvent.keyDown(box(), { key: "Enter", shiftKey: true })).toBe(true);
    expect(onReadNow).not.toHaveBeenCalled();
    cleanup();
    const second = renderBox({ value: "{" });
    fireEvent.keyDown(box(), { key: "Enter", metaKey: true });
    expect(second.onReadNow).toHaveBeenCalledTimes(1);
  });
});

describe("PasteBox, a refusal", () => {
  it("has a line for every refusal code but an empty paste, and the line is the box's description", () => {
    for (const code of PASTE_REFUSAL_CODES) {
      if (code === "empty") {
        expect(PASTE_REFUSAL_LINES.empty).toBeNull();
        continue;
      }
      expect(PASTE_REFUSAL_LINES[code], code).toBeTruthy();
    }
    expect(PASTE_REFUSAL_LINES.input_reference).toBe(ADD_LINES.input_reference({ engine: "", server: "" }));
    renderBox({ value: "cd x && npx y", refusal: "shell_syntax" });
    const line = screen.getByText(PASTE_REFUSAL_LINES.shell_syntax!);
    expect(box().getAttribute("aria-describedby")).toBe(line.id);
    expect(box().getAttribute("aria-invalid")).toBe("true");
  });

  it("the lines name no value, no engine and no count of what was pasted", () => {
    for (const line of Object.values(PASTE_REFUSAL_LINES)) {
      if (line === null) continue;
      expect(line).not.toMatch(/claude|codex|gemini|antigravity/i);
    }
  });
});

describe("PasteBox, the Registry", () => {
  const server: NewServer = { name: "weather", launch: { kind: "command", command: "npx", args: ["-y", "w"] }, env: [], headers: [] };
  const registryApi: RegistryApi = {
    search: async () => ({
      results: [{ registry_name: "io.x/weather", version: "1.0.0", description: "w", repository_url: null, published_at: null, kind: "npm", refused: null }],
      next_cursor: null,
    }),
    entry: async () => server,
  };

  it("opens the search under the link, and a fill goes to the parent", async () => {
    const { onRegistryFill } = renderBox({ registryApi });
    const link = screen.getByRole("button", { name: "Search the MCP Registry" });
    expect(link.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(link);
    expect(link.getAttribute("aria-expanded")).toBe("true");
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "weather" } });
    fireEvent.submit(screen.getByRole("searchbox").closest("form")!);
    fireEvent.click(await screen.findByRole("button", { name: /^(Add|Use)$/ }));
    await vi.waitFor(() => expect(onRegistryFill).toHaveBeenCalledWith(server));
    // The listing is in the box now; the search closes behind it.
    expect(link.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("searchbox")).toBeNull();
  });
});

describe("PasteBox, what it never does", () => {
  it("draws no link, and keeps nothing in browser storage", () => {
    const set = vi.spyOn(Storage.prototype, "setItem");
    const { view } = renderBox({ value: "https://x.example/mcp" });
    fireEvent.change(box(), { target: { value: "https://y.example/mcp" } });
    expect(view.container.querySelector("a")).toBeNull();
    expect(set).not.toHaveBeenCalled();
    set.mockRestore();
  });
});
