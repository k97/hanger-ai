import { describe, it, expect } from "vitest";
import {
  askLine,
  changeCopy,
  decideFailureLine,
  pillLine,
  approvedLine,
  proposalUndoneLine,
  NOT_SAVED_LINE,
  undoFailureLine,
} from "./proposalCopy";
import type { Change, Preview } from "../types/mcpProposals";

// Every expected string is Gate N's ("N: The approval surface") in
// docs/plans/2026-11-28-mcp-phase2-plan.md, or Gate G3's not_saved line,
// with the placeholders filled from these previews.

const server = (change: Change, over: Partial<Preview> = {}): Preview => ({
  id: "00000000-0000-4000-8000-000000000001",
  at_ms: 1795566217263,
  expires_at_ms: 1795566817263,
  asked_by: "Engine A",
  undo: false,
  name: "alpha",
  to: "off",
  target: { kind: "server", engine_id: "x", engine_name: "Engine X", config_path: "~/.x/config.toml" },
  change,
  ...over,
});

const skill = (change: Change, over: Partial<Preview> = {}): Preview => ({
  ...server(change),
  name: "figma",
  target: { kind: "skill" },
  ...over,
});

describe("askLine", () => {
  it("names the asker, the item, the direction and the engine", () => {
    expect(askLine(server({ type: "nothing" }))).toBe("Engine A asks to switch alpha off for Engine X");
    expect(askLine(server({ type: "nothing" }, { to: "on" }))).toBe("Engine A asks to switch alpha on for Engine X");
  });
  it("says every engine for a skill", () => {
    expect(askLine(skill({ type: "move_skill" }))).toBe("Engine A asks to switch figma off for every engine");
  });
  it("names Hanger's own agent as the backend sends it, for a write", () => {
    // `approve.rs` turns the stored asker `hanger-agent` into this name.
    const agent = { asked_by: "Hanger's Agent" };
    expect(askLine(server({ type: "nothing" }, agent))).toBe("Hanger's Agent asks to switch alpha off for Engine X");
    expect(askLine(skill({ type: "move_skill" }, agent))).toBe("Hanger's Agent asks to switch figma off for every engine");
    expect(pillLine({ proposals: [server({ type: "nothing" }, agent)], count: 1 })).toBe("Hanger's Agent asks to switch alpha off for Engine X");
  });
  it("names an unknown client as an engine", () => {
    expect(askLine(server({ type: "nothing" }, { asked_by: null }))).toBe(
      "An engine asks to switch alpha off for Engine X"
    );
  });
  it("says it can't tell for a change with no direction (an Undo whose proposal is gone)", () => {
    // \`approve.rs\` \`unknown()\`: no name, no direction, an empty server target.
    const lost = server(
      { type: "unavailable", code: "not_undoable" },
      { undo: true, name: "", to: null, target: { kind: "server", engine_id: "", engine_name: "", config_path: "" } }
    );
    expect(askLine(lost)).toBe("Hanger can't tell what this change was any more, so it can't make it. Decline it and ask the engine again.");
    expect(pillLine({ proposals: [lost], count: 1 })).toBe("Hanger can't tell what this change was any more, so it can't make it. Decline it and ask the engine again.");
  });
  it("uses switchedLine's back on and again forms for an Undo", () => {
    expect(askLine(server({ type: "nothing" }, { undo: true, to: "on" }))).toBe(
      "Engine A asks to switch alpha back on for Engine X"
    );
    expect(askLine(server({ type: "nothing" }, { undo: true, to: "off" }))).toBe(
      "Engine A asks to switch alpha off for Engine X again"
    );
  });
});

describe("pillLine", () => {
  it("is the one proposal's line when one waits", () => {
    const p = server({ type: "nothing" });
    expect(pillLine({ proposals: [p], count: 1 })).toBe("Engine A asks to switch alpha off for Engine X");
  });
  it("is the backend's count when more wait", () => {
    const p = server({ type: "nothing" });
    // Synthetic: the backend always sends `count == proposals.len()`. One
    // preview under a count of 3 proves the figure is `count`, not a length.
    expect(pillLine({ proposals: [p], count: 3 })).toBe("3 changes are waiting for you");
    expect(pillLine({ proposals: [p, p], count: 2 })).toBe("2 changes are waiting for you");
  });
});

describe("changeCopy", () => {
  it("lines: names the file, then the lines verbatim", () => {
    const lines = ["- enabled = true", "+ enabled = false"];
    expect(changeCopy(server({ type: "lines", lines }))).toEqual({
      line: "Hanger will change ~/.x/config.toml:",
      code: lines,
    });
  });
  it("withheld", () => {
    expect(changeCopy(server({ type: "withheld" }))).toEqual({
      line: "Hanger will change ~/.x/config.toml. The lines hold more than the switch, so they aren't shown.",
      code: [],
    });
  });
  it("command: the argv joined by spaces", () => {
    expect(changeCopy(server({ type: "command", argv: ["claude", "mcp", "remove", "alpha", "-s", "user"] }))).toEqual({
      line: "Hanger will run:",
      code: ["claude mcp remove alpha -s user"],
    });
  });
  it("move_skill, off and on", () => {
    expect(changeCopy(skill({ type: "move_skill" })).line).toBe(
      "Hanger will move figma out of the global store into its keep."
    );
    expect(changeCopy(skill({ type: "move_skill" }, { to: "on" })).line).toBe(
      "Hanger will put figma back in the global store."
    );
  });
  it("nothing", () => {
    expect(changeCopy(server({ type: "nothing" })).line).toBe("It's already that way. Approving changes nothing.");
  });
  it("unavailable: then the switch's own failure line", () => {
    expect(changeCopy(server({ type: "unavailable", code: "unparseable" })).line).toBe(
      "Hanger can't make this change now. Hanger can't read ~/.x/config.toml. Fix it in an editor and try again."
    );
    expect(changeCopy(skill({ type: "unavailable", code: "already_there" }, { to: "on" })).line).toBe(
      "Hanger can't make this change now. There's a skill named figma in the global store again. Hanger changed nothing and kept its copy."
    );
  });
});

describe("decideFailureLine", () => {
  const p = server({ type: "nothing" });
  it("has Gate N's words for the decision's own codes", () => {
    expect(decideFailureLine("not_waiting", p)).toBe("This change was already approved or declined.");
    expect(decideFailureLine("expired", p)).toBe("This change expired. Ask the engine again.");
    expect(decideFailureLine("not_found", p)).toBe("Hanger can't find that change any more.");
  });
  it("is the switch's line for a switch code", () => {
    expect(decideFailureLine("not_undoable", p)).toBe("This can't be undone now. The file has changed since.");
    expect(decideFailureLine("cli_not_found", p)).toBe("Hanger couldn't find the Engine X command on this machine.");
    expect(decideFailureLine("not_undoable", skill({ type: "move_skill" }))).toBe(
      "This can't be undone now. The skill has moved since."
    );
  });
  it("quotes nothing for a code it does not know", () => {
    expect(decideFailureLine("toString", p)).toBe("Hanger couldn't make that change. Nothing was changed.");
  });
  it("has G3's not_saved line", () => {
    expect(NOT_SAVED_LINE).toBe(
      "Hanger made the change but couldn't record it, so there's no Undo here. Switch it back from its own row."
    );
  });
});

describe("approvedLine and proposalUndoneLine", () => {
  it("say what happened in switchedLine's words", () => {
    const p = server({ type: "lines", lines: [] });
    expect(approvedLine(p)).toBe("alpha is off for Engine X.");
    expect(proposalUndoneLine(p)).toBe("alpha is back on for Engine X.");
    expect(approvedLine(server({ type: "nothing" }, { undo: true, to: "on" }))).toBe("alpha is back on for Engine X.");
  });
  it("in skillSwitchedLine's words for a skill", () => {
    const p = skill({ type: "move_skill" });
    expect(approvedLine(p)).toBe("figma is off for every engine.");
    expect(proposalUndoneLine(p)).toBe("figma is back on for every engine.");
  });
});

describe("a preset load", () => {
  const preset = (over: Partial<Preview> = {}): Preview => ({
    ...server({ type: "lines", lines: ["Codex · github · off", "Codex · idle · on"] }),
    name: "Coding",
    to: null,
    target: { kind: "profile", profile: "Coding", change_count: 2, skipped_count: 0 },
    ...over,
  });
  it("is asked as a preset, not as the unknown change a null direction otherwise reads as", () => {
    expect(askLine(preset())).toBe("Engine A asks to load the Coding preset");
    expect(askLine(preset({ undo: true }))).toBe("Engine A asks to take back the Coding preset");
  });
  it("says how many servers, from the backend's count, then the lines verbatim", () => {
    expect(changeCopy(preset())).toEqual({
      line: "Hanger will switch 2 servers to match the Coding preset:",
      code: ["Codex · github · off", "Codex · idle · on"],
    });
    const one = preset({ target: { kind: "profile", profile: "Coding", change_count: 1, skipped_count: 0 } });
    expect(changeCopy(one).line).toBe("Hanger will switch 1 server to match the Coding preset:");
    expect(changeCopy(preset({ undo: true })).line).toBe("Hanger will take back 2 changes the Coding preset made:");
  });
  it("says what happened", () => {
    expect(approvedLine(preset())).toBe("Loaded the Coding preset.");
    expect(proposalUndoneLine(preset())).toBe("Took back the Coding preset.");
  });
  it("reads a load that stopped partway as part of it, without naming an engine", () => {
    expect(approvedLine(preset(), "write_failed")).toBe(
      "Loaded part of the Coding preset. One switch failed, so Hanger stopped there."
    );
    expect(approvedLine(preset())).toBe("Loaded the Coding preset.");
  });
  it("says an Undo that stopped partway put some back, then the code's own line", () => {
    expect(undoFailureLine("write_failed", preset())).toBe(
      "Hanger put some of the Coding preset's switches back, then stopped. Take back the rest from Recent changes. Hanger couldn't write the change. The list shows where things stand now."
    );
    expect(decideFailureLine("write_failed", preset({ undo: true }))).toBe(undoFailureLine("write_failed", preset()));
    expect(undoFailureLine("expired", preset())).toBe("This change expired. Ask the engine again.");
  });
  it("renders no line with an empty engine or a doubled space, for any code", () => {
    const codes = [
      "changed_since_read", "would_not_come_back", "cli_not_found", "cli_failed", "not_verified", "already_there",
      "not_undoable", "unparseable", "write_failed", "read_only", "not_found", "wrong_engine", "name_refused", "mystery",
    ];
    for (const code of codes) {
      for (const line of [decideFailureLine(code, preset()), decideFailureLine(code, preset({ undo: true })), undoFailureLine(code, preset())]) {
        expect(line, `${code}: ${line}`).not.toMatch(/ {2}|^'s|\bthe the\b|\bfor \./);
      }
    }
    expect(decideFailureLine("changed_since_read", preset())).toBe(
      "A config file changed while Hanger was working. Nothing was written. Try again."
    );
  });
  it("does not say some were put back when the code fails before any write", () => {
    for (const code of ["not_undoable", "not_found", "cli_not_found", "cli_failed", "wrong_engine"]) {
      expect(undoFailureLine(code, preset()), code).not.toMatch(/put some/);
    }
    expect(undoFailureLine("cli_not_found", preset())).toBe("Hanger couldn't make that change. Nothing was changed.");
  });
});

describe("an add or remove proposal", () => {
  const entry = (verb: "add" | "remove", over: Partial<Preview> = {}) =>
    server({ type: "lines", lines: ["+ x"] }, { to: null, entry: verb, ...over });

  it("asks to add or remove, and reads its Undo card as the way back", () => {
    expect(askLine(entry("add"))).toBe("Engine A asks to add alpha to Engine X");
    expect(askLine(entry("remove"))).toBe("Engine A asks to remove alpha from Engine X");
    expect(askLine(entry("add", { undo: true }))).toBe("Engine A asks to take alpha back out of Engine X");
    expect(askLine(entry("remove", { undo: true }))).toBe("Engine A asks to put alpha back in Engine X");
  });
  it("still falls to the unknown-change line with no verb and no direction", () => {
    expect(askLine(server({ type: "nothing" }, { to: null }))).toMatch(/can't tell what this change was/);
  });
  it("says what happened after an approval, and after its Undo", () => {
    expect(approvedLine(entry("add"))).toBe("alpha is added to Engine X.");
    expect(approvedLine(entry("remove"))).toBe("alpha is removed from Engine X.");
    expect(approvedLine(entry("add", { undo: true }))).toBe("alpha is removed from Engine X.");
    expect(approvedLine(entry("remove", { undo: true }))).toBe("alpha is back in Engine X.");
  });
  it("says the way back after the app's own Undo", () => {
    expect(proposalUndoneLine(entry("add"))).toBe("alpha is removed from Engine X.");
    expect(proposalUndoneLine(entry("remove"))).toBe("alpha is back in Engine X.");
  });
  it("withholds its lines for a reason that is true of an add or remove", () => {
    const withheld = (verb: "add" | "remove", undo = false) => changeCopy(entry(verb, { undo, change: { type: "withheld" } })).line;
    expect(withheld("remove")).toBe("Hanger will take alpha out of ~/.x/config.toml. The lines can hold a secret, so they aren't shown.");
    expect(withheld("add")).toBe("Hanger will add alpha to ~/.x/config.toml. The lines can hold a secret, so they aren't shown.");
    expect(withheld("add", true)).toBe("Hanger will take alpha out of ~/.x/config.toml. The lines can hold a secret, so they aren't shown.");
    expect(withheld("remove", true)).toBe("Hanger will put alpha back in ~/.x/config.toml. The lines can hold a secret, so they aren't shown.");
  });
  it("says Claude Code's add runs add-json with the lines shown, and a file engine's changes the file", () => {
    const claude = { kind: "server" as const, engine_id: "claude-code", engine_name: "Claude Code", config_path: "~/.claude.json" };
    const lines = ["+ {", '+   "command": "npx"', "+ }"];
    expect(changeCopy(entry("add", { target: claude, change: { type: "lines", lines } }))).toEqual({
      line: "Hanger will run claude mcp add-json to add alpha with this entry:",
      code: lines,
    });
    expect(changeCopy(entry("add")).line).toBe("Hanger will change ~/.x/config.toml:");
    expect(changeCopy(entry("add", { target: claude, undo: true })).line).toBe("Hanger will change ~/.claude.json:");
  });
  it("leaves a switch's withheld line alone", () => {
    expect(changeCopy(server({ type: "withheld" })).line).toMatch(/hold more than the switch/);
  });
});

describe("a read the agent asks for", () => {
  const read = (tool: "engine_context" | "reach", over: Partial<Preview> = {}): Preview => ({
    ...server({ type: "nothing" }),
    asked_by: null,
    to: null,
    name: tool === "reach" ? "figma" : "Engine X",
    target: tool === "reach" ? { kind: "read", tool, engine_id: null } : { kind: "read", tool, engine_id: "x" },
    ...over,
  });
  it("is asked by Hanger's Agent, not by the client's name", () => {
    expect(askLine(read("engine_context"))).toBe("Hanger's Agent asks to read Engine X's MCP servers");
    expect(askLine(read("reach", { asked_by: "Engine A" }))).toBe("Hanger's Agent asks to read which engines reach figma");
    expect(pillLine({ proposals: [read("reach")], count: 1 })).toBe("Hanger's Agent asks to read which engines reach figma");
  });
  it("says Hanger changes nothing, in place of the write's already-that-way line", () => {
    expect(changeCopy(read("reach")).line).toBe(
      "Hanger changes nothing. Approving lets the agent read this for the rest of this run."
    );
    expect(changeCopy(server({ type: "nothing" })).line).toBe("It's already that way. Approving changes nothing.");
  });
  it("says what approving granted", () => {
    expect(approvedLine(read("engine_context"))).toBe("Hanger's Agent can read Engine X's MCP servers for the rest of this run.");
    expect(approvedLine(read("reach"))).toBe("Hanger's Agent can read which engines reach figma for the rest of this run.");
  });
});
