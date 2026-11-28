// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import type { NewServer, RegistryResult, RegistrySearch as Search } from "../types/newServer";

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invokeMock(cmd, args),
}));
const openUrlMock = vi.fn((_url: string) => Promise.resolve());
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: (u: string) => openUrlMock(u) }));

import RegistrySearch from "./RegistrySearch";

const ok = (over: Partial<RegistryResult> = {}): RegistryResult => ({
  registry_name: "io.acme/files",
  version: "1.2.3",
  description: "Reads files.",
  repository_url: "https://github.com/acme/files",
  published_at: new Date(Date.now() - 3 * 86_400_000).toISOString(),
  kind: "npm",
  refused: null,
  ...over,
});
const SERVER: NewServer = {
  name: "files",
  launch: { kind: "command", command: "npx", args: ["-y", "@acme/files@1.2.3"] },
  env: [],
  headers: [],
};

let searches: (Search | string)[] = [];
beforeEach(() => {
  searches = [];
  invokeMock.mockReset();
  openUrlMock.mockClear();
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "search_mcp_registry") {
      const next = searches.shift();
      if (typeof next === "string") throw next;
      return next;
    }
    if (cmd === "get_mcp_registry_entry") return SERVER;
    throw new Error(`unexpected ${cmd}`);
  });
});
afterEach(cleanup);

function search(q: string) {
  fireEvent.change(screen.getByLabelText("Search the MCP Registry"), { target: { value: q } });
  fireEvent.submit(screen.getByLabelText("Search the MCP Registry").closest("form")!);
}

describe("RegistrySearch", () => {
  it("names the field, hints, and shows nothing absent before an answer", () => {
    render(<RegistrySearch onFill={() => {}} />);
    expect((screen.getByLabelText("Search the MCP Registry") as HTMLInputElement).placeholder).toBe(
      "Server name or keyword",
    );
    expect(screen.getByText("Searches the official MCP Registry. Hanger adds only an exact version.")).toBeTruthy();
    expect(screen.queryByText(/No servers match/)).toBeNull();
  });

  it("searches on submit, shows pending, then the rows", async () => {
    searches = [{ results: [ok()], next_cursor: null }];
    render(<RegistrySearch onFill={() => {}} />);
    search("files");
    expect(screen.getByText("Searching the MCP Registry.")).toBeTruthy();
    expect(await screen.findByText("io.acme/files")).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("search_mcp_registry", { query: "files", cursor: null });
    expect(screen.queryByText("Searching the MCP Registry.")).toBeNull();
    expect(screen.getByText("1.2.3")).toBeTruthy();
    expect(screen.getByText("Reads files.")).toBeTruthy();
    expect(screen.getByText("3 days ago")).toBeTruthy();
  });

  it("opens the repository from its link text, which carries the external-link icon", async () => {
    searches = [{ results: [ok()], next_cursor: null }];
    render(<RegistrySearch onFill={() => {}} />);
    search("files");
    const link = await screen.findByRole("button", { name: /github\.com\/acme\/files/ });
    expect(link.querySelector("svg")).toBeTruthy();
    fireEvent.click(link);
    expect(openUrlMock).toHaveBeenCalledWith("https://github.com/acme/files");
  });

  it("gives a refused row no Add button and its reason", async () => {
    searches = [
      { results: [ok(), ok({ registry_name: "io.acme/old", refused: "not_active" })], next_cursor: null },
    ];
    render(<RegistrySearch onFill={() => {}} />);
    search("acme");
    await screen.findByText("io.acme/old");
    expect(screen.getAllByRole("button", { name: "Add" })).toHaveLength(1);
    expect(screen.getByText("The Registry marks this version as deprecated or deleted.")).toBeTruthy();
  });

  it("fetches the exact version and hands the NewServer to onFill", async () => {
    searches = [{ results: [ok()], next_cursor: null }];
    const onFill = vi.fn();
    render(<RegistrySearch onFill={onFill} />);
    search("files");
    fireEvent.click(await screen.findByRole("button", { name: "Add" }));
    await waitFor(() => expect(onFill).toHaveBeenCalledWith(SERVER));
    expect(invokeMock).toHaveBeenCalledWith("get_mcp_registry_entry", {
      registryName: "io.acme/files",
      version: "1.2.3",
    });
  });

  it("says nothing matches only once an answer has arrived", async () => {
    searches = [{ results: [], next_cursor: null }];
    render(<RegistrySearch onFill={() => {}} />);
    search("zzz");
    expect(screen.queryByText("No servers match zzz.")).toBeNull();
    expect(await screen.findByText("No servers match zzz.")).toBeTruthy();
  });

  it("says why a search failed, through switchCopy", async () => {
    searches = ["registry_unreachable"];
    render(<RegistrySearch onFill={() => {}} />);
    search("files");
    expect(
      await screen.findByText("Hanger couldn't reach the MCP Registry. Check your connection and try again."),
    ).toBeTruthy();
    expect(screen.queryByText(/No servers match/)).toBeNull();
  });

  it("appends More results with the cursor, and drops the button at the end", async () => {
    searches = [
      { results: [ok()], next_cursor: "c1" },
      { results: [ok({ registry_name: "io.acme/two" })], next_cursor: null },
    ];
    render(<RegistrySearch onFill={() => {}} />);
    search("acme");
    fireEvent.click(await screen.findByRole("button", { name: "More results" }));
    await screen.findByText("io.acme/two");
    expect(invokeMock).toHaveBeenLastCalledWith("search_mcp_registry", { query: "acme", cursor: "c1" });
    expect(screen.getByText("io.acme/files")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "More results" })).toBeNull();
  });

  it("shows a refusal that arrives when the entry is fetched", async () => {
    searches = [{ results: [ok()], next_cursor: null }];
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "search_mcp_registry") return searches.shift();
      throw "needs_runtime_argument";
    });
    render(<RegistrySearch onFill={() => {}} />);
    search("files");
    fireEvent.click(await screen.findByRole("button", { name: "Add" }));
    expect(await screen.findByText("This package needs an argument that Hanger's form can't fill in yet.")).toBeTruthy();
  });

  it("fetches an entry once on a double-click", async () => {
    searches = [{ results: [ok()], next_cursor: null }];
    const onFill = vi.fn();
    render(<RegistrySearch onFill={onFill} />);
    search("files");
    const add = await screen.findByRole("button", { name: "Add" });
    fireEvent.click(add);
    fireEvent.click(add);
    await waitFor(() => expect(onFill).toHaveBeenCalledTimes(1));
    expect(invokeMock.mock.calls.filter((c) => c[0] === "get_mcp_registry_entry")).toHaveLength(1);
  });

  it("drops a search answer that is not the latest request", async () => {
    let release!: (a: Search) => void;
    const slow = new Promise<Search>((r) => (release = r));
    invokeMock.mockImplementation(async (_cmd: string, args?: Record<string, unknown>) =>
      args?.query === "old" ? slow : { results: [ok({ registry_name: "io.acme/new" })], next_cursor: null },
    );
    render(<RegistrySearch onFill={() => {}} />);
    search("old");
    search("new");
    await screen.findByText("io.acme/new");
    release({ results: [ok({ registry_name: "io.acme/stale" })], next_cursor: null });
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByText("io.acme/stale")).toBeNull();
    expect(screen.getByText("io.acme/new")).toBeTruthy();
  });
});
