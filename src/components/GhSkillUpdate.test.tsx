// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import GhSkillUpdate from "./GhSkillUpdate";
import { LOCAL_SKILL } from "../__tests__/ghSkillFixtures";

/** Update, on a store skill gh lists: the button, or the ruled line that
 *  says why there is none. */

afterEach(cleanup);

describe("GhSkillUpdate", () => {
  it("a listed skill with a source and no pin shows Update", () => {
    const onUpdate = vi.fn();
    render(<GhSkillUpdate skill={LOCAL_SKILL} onUpdate={onUpdate} pending={false} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(onUpdate).toHaveBeenCalledTimes(1);
  });

  it("is held while an update runs", () => {
    render(<GhSkillUpdate skill={LOCAL_SKILL} onUpdate={vi.fn()} pending />);
    expect((screen.getByRole("button", { name: "Update" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("a pinned skill shows no Update, and says why", () => {
    render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, pinned: true }} onUpdate={vi.fn()} pending={false} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(screen.getByText("h1-sample is pinned to one version, so gh won't update it.")).toBeTruthy();
  });

  it("a skill gh has no source for shows no Update, and says why", () => {
    render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, source_url: null }} onUpdate={vi.fn()} pending={false} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(screen.getByText("gh doesn't know where h1-sample came from, so it can't update it.")).toBeTruthy();
  });

  it("a listed skill whose folder is not in the store shows nothing", () => {
    const { container } = render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, switch: null }} onUpdate={vi.fn()} pending={false} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(container.textContent).toBe("");
  });

  it("a listed skill with a source and no pin draws nothing here: its Update is in the header ⋮", () => {
    const { container } = render(<GhSkillUpdate skill={LOCAL_SKILL} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(container.textContent).toBe("");
  });
});
