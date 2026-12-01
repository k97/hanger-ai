// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import HangerSkillUpdate from "./HangerSkillUpdate";
import type { SkillSourceRow } from "../types/skillSources";

afterEach(cleanup);

/** Update, on the inspector of a skill Hanger installed itself: where it came from, the button, and what the last press said. */

const SOURCE: SkillSourceRow = { name: "pdf-tools", repo: "owner1/skills", commit: "c6c7ee0fccacd621aa968a4aa2a486caafe6e794", changed_locally: false, path: "/Users/demo/.agents/skills/pdf-tools" };

describe("HangerSkillUpdate", () => {
  it("says where the skill came from and offers Update", () => {
    const onUpdate = vi.fn();
    render(<HangerSkillUpdate source={SOURCE} pending={false} line={null} onUpdate={onUpdate} />);
    expect(screen.getByText("Installed by Hanger from owner1/skills at c6c7ee0fccac.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(onUpdate).toHaveBeenCalledTimes(1);
  });

  it("says when the person has changed the folder since", () => {
    render(<HangerSkillUpdate source={{ ...SOURCE, changed_locally: true }} pending={false} line={null} onUpdate={vi.fn()} />);
    expect(screen.getByText("Installed by Hanger from owner1/skills at c6c7ee0fccac. You've changed it since.")).toBeTruthy();
  });

  it("is held while a check runs", () => {
    render(<HangerSkillUpdate source={SOURCE} pending line={null} onUpdate={vi.fn()} />);
    expect((screen.getByRole("button", { name: "Update" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("shows what the last press said, as a status", () => {
    render(<HangerSkillUpdate source={SOURCE} pending={false} line="pdf-tools is up to date." onUpdate={vi.fn()} />);
    expect(screen.getByRole("status").textContent).toBe("pdf-tools is up to date.");
  });

  it("draws a stranger's repository name as text, never as markup", () => {
    render(<HangerSkillUpdate source={{ ...SOURCE, repo: "<img src=x onerror=alert(1)>" }} pending={false} line={null} onUpdate={vi.fn()} />);
    expect(document.querySelector("img")).toBeNull();
  });
});
