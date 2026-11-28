// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import GhSkillPreview from "./GhSkillPreview";
import { PDF_HIT } from "../__tests__/ghSkillFixtures";

/** A skill from GitHub in the inspector: its text as gh shows it, the
 *  warning above it, and Install. */

afterEach(cleanup);

const TEXT = "---\nname: pdf\ndescription: Read, merge and fill PDF files.\n---\n\n# PDF\n";

describe("GhSkillPreview", () => {
  it("asks gh for the hit's text and shows the heading, the warning and the text", async () => {
    const preview = vi.fn(async () => TEXT);
    render(<GhSkillPreview hit={PDF_HIT} preview={preview} onInstall={vi.fn()} installing={false} />);
    expect(preview).toHaveBeenCalledWith("SpaceZephyr/myskill", "pdf");
    expect(screen.getByRole("heading", { name: "pdf from SpaceZephyr/myskill" })).toBeTruthy();
    expect(
      screen.getByText("Skills from GitHub aren't checked by GitHub or by Hanger. Read it before you install it.")
    ).toBeTruthy();
    await waitFor(() => expect(screen.getByTestId("gh-preview-text").textContent).toBe(TEXT));
  });

  it("Install installs the hit, and is held while it runs", () => {
    const onInstall = vi.fn();
    const { rerender } = render(
      <GhSkillPreview hit={PDF_HIT} preview={vi.fn(async () => TEXT)} onInstall={onInstall} installing={false} />
    );
    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(onInstall).toHaveBeenCalledTimes(1);
    rerender(<GhSkillPreview hit={PDF_HIT} preview={vi.fn(async () => TEXT)} onInstall={onInstall} installing />);
    expect((screen.getByRole("button", { name: "Install" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("a failed preview renders the code's ruled line and no raw text", async () => {
    render(
      <GhSkillPreview hit={PDF_HIT} preview={vi.fn(async () => Promise.reject("cli_refused"))} onInstall={vi.fn()} installing={false} />
    );
    await waitFor(() => expect(screen.getByText("gh didn't make the change.")).toBeTruthy());
    cleanup();
    render(
      <GhSkillPreview
        hit={PDF_HIT}
        preview={vi.fn(async () => Promise.reject(new Error("raw: /Users/demo")))}
        onInstall={vi.fn()}
        installing={false}
      />
    );
    await waitFor(() => expect(screen.getByTestId("gh-preview-failure")).toBeTruthy());
    expect(screen.getByTestId("gh-preview-failure").textContent).not.toMatch(/raw|Users|Error/);
  });

  it("an installed hit says so in place of Install", () => {
    render(<GhSkillPreview hit={PDF_HIT} preview={vi.fn(async () => TEXT)} onInstall={vi.fn()} installing={false} installed />);
    expect(screen.getByText("pdf is installed in the global store.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  });

  it("a hit not installed still offers Install", () => {
    render(<GhSkillPreview hit={PDF_HIT} preview={vi.fn(async () => TEXT)} onInstall={vi.fn()} installing={false} installed={false} />);
    expect(screen.getByRole("button", { name: "Install" })).toBeTruthy();
    expect(screen.queryByText(/is installed in the global store/)).toBeNull();
  });
});
