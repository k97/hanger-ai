// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within } from "@testing-library/react";
import ProposalBand from "./ProposalBand";
import type { Change, Preview } from "../types/mcpProposals";

afterEach(cleanup);

let n = 0;
const preview = (change: Change, over: Partial<Preview> = {}): Preview => ({
  id: `00000000-0000-4000-8000-00000000000${++n}`,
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

const band = (proposals: Preview[], onDecide = vi.fn(), isBusy: (id: string) => boolean = () => false) =>
  render(
    <ProposalBand
      proposals={proposals}
      onDecide={onDecide}
      isBusy={isBusy}
      approveLabel="Approve"
      declineLabel="Decline"
    />
  );

describe("ProposalBand", () => {
  it("renders nothing with no proposals", () => {
    const { container } = band([]);
    expect(container.innerHTML).toBe("");
  });

  it("heads each change with the pill's line", () => {
    band([preview({ type: "nothing" })]);
    expect(screen.getByText("Engine A asks to switch alpha off for Engine X")).toBeTruthy();
  });

  it("shows each Lines line verbatim", () => {
    const lines = ['- "alpha": { "enabled": true }', '+ "alpha": { "enabled": false }'];
    band([preview({ type: "lines", lines })]);
    expect(screen.getByText("Hanger will change ~/.x/config.toml:")).toBeTruthy();
    for (const line of lines) expect(screen.getByText(line)).toBeTruthy();
  });

  it("shows a Command's argv joined by spaces", () => {
    band([preview({ type: "command", argv: ["claude", "mcp", "remove", "alpha", "-s", "user"] })]);
    expect(screen.getByText("Hanger will run:")).toBeTruthy();
    expect(screen.getByText("claude mcp remove alpha -s user")).toBeTruthy();
  });

  it("has Gate N's line for Withheld, MoveSkill, Nothing and Unavailable", () => {
    band([
      preview({ type: "withheld" }),
      preview({ type: "move_skill" }, { name: "figma", target: { kind: "skill" } }),
      preview({ type: "nothing" }),
      preview({ type: "unavailable", code: "read_only" }),
    ]);
    expect(
      screen.getByText(
        "Hanger will change ~/.x/config.toml. The lines hold more than the switch, so they aren't shown."
      )
    ).toBeTruthy();
    expect(screen.getByText("Hanger will move figma out of the global store into its keep.")).toBeTruthy();
    expect(screen.getByText("It's already that way. Approving changes nothing.")).toBeTruthy();
    expect(screen.getByText("Hanger can't make this change now. Hanger can't switch this server.")).toBeTruthy();
  });

  it("Approve and Decline decide that proposal", () => {
    const onDecide = vi.fn();
    const first = preview({ type: "nothing" });
    const second = preview({ type: "nothing" }, { name: "beta" });
    band([first, second], onDecide);
    const items = screen.getAllByRole("listitem");
    fireEvent.click(within(items[1]).getByRole("button", { name: "Approve" }));
    expect(onDecide).toHaveBeenLastCalledWith(second, true);
    fireEvent.click(within(items[0]).getByRole("button", { name: "Decline" }));
    expect(onDecide).toHaveBeenLastCalledWith(first, false);
  });

  it("heads a change Hanger can't describe with G3's line", () => {
    band([
      preview(
        { type: "unavailable", code: "not_undoable" },
        { undo: true, name: "", to: null, target: { kind: "server", engine_id: "", engine_name: "", config_path: "" } }
      ),
    ]);
    expect(screen.getByText("Hanger can't tell what this change was any more, so it can't make it. Decline it and ask the engine again.")).toBeTruthy();
  });

  it("disables both buttons while that proposal's decision runs", () => {
    const busy = preview({ type: "nothing" });
    const idle = preview({ type: "nothing" }, { name: "beta" });
    band([busy, idle], vi.fn(), (id) => id === busy.id);
    const [first, second] = screen.getAllByRole("listitem");
    expect((within(first).getByRole("button", { name: "Approve" }) as HTMLButtonElement).disabled).toBe(true);
    expect((within(first).getByRole("button", { name: "Decline" }) as HTMLButtonElement).disabled).toBe(true);
    expect((within(second).getByRole("button", { name: "Approve" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("lists at most five, oldest first", () => {
    const six = Array.from({ length: 6 }, (_, i) => preview({ type: "nothing" }, { name: `s${i}` }));
    band(six);
    const items = screen.getAllByRole("listitem");
    expect(items.map((li) => li.textContent?.includes("switch s0"))[0]).toBe(true);
    expect(screen.queryByText(/switch s5 /)).toBeNull();
  });

  it("heads a write the agent filed with Hanger's Agent", () => {
    band([preview({ type: "nothing" }, { asked_by: "Hanger's Agent" })]);
    expect(screen.getByText("Hanger's Agent asks to switch alpha off for Engine X")).toBeTruthy();
  });

  it("draws a read with the read lines and still offers Approve and Decline", () => {
    band([
      preview(
        { type: "nothing" },
        { asked_by: null, to: null, name: "Engine X", target: { kind: "read", tool: "engine_context", engine_id: "x" } }
      ),
    ]);
    expect(screen.getByText("Hanger's Agent asks to read Engine X's MCP servers")).toBeTruthy();
    expect(screen.getByText("Hanger changes nothing. Approving lets the agent read this for the rest of this run.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Approve" })).toBeTruthy();
  });
});
