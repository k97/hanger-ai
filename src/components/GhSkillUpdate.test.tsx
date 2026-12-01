// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import GhSkillUpdate from "./GhSkillUpdate";
import { LOCAL_SKILL } from "../__tests__/ghSkillFixtures";

/** The ruled line under a store skill's name that says why gh won't update it. The Update
 *  itself is in the header ⋮ (AssetActions). */

afterEach(cleanup);

describe("GhSkillUpdate", () => {
  it("a pinned skill shows no Update, and says why", () => {
    render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, pinned: true }} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(screen.getByText("h1-sample is pinned to one version, so gh won't update it.")).toBeTruthy();
  });

  it("a skill gh has no source for shows no Update, and says why", () => {
    render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, source_url: null }} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(screen.getByText("gh doesn't know where h1-sample came from, so it can't update it.")).toBeTruthy();
  });

  it("a listed skill whose folder is not in the store shows nothing", () => {
    const { container } = render(<GhSkillUpdate skill={{ ...LOCAL_SKILL, switch: null }} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(container.textContent).toBe("");
  });

  it("a listed skill with a source and no pin draws nothing here: its Update is in the header ⋮", () => {
    const { container } = render(<GhSkillUpdate skill={LOCAL_SKILL} />);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(container.textContent).toBe("");
  });
});
