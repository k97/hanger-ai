// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import GhSkillFinder from "./GhSkillFinder";
import { PDF_HIT, searchOf } from "../__tests__/ghSkillFixtures";
import type { GhStatus } from "../types/vendorCli";

/**
 * Find on GitHub, at the head of Global's Skills group (layout C of
 * docs/design-ref-prototypes/2026-11-28-skill-surface-options.html): closed
 * until asked, then a field and gh's results, which are not inventory.
 */

afterEach(cleanup);

function open(props: Partial<Parameters<typeof GhSkillFinder>[0]> = {}) {
  const search = props.search ?? vi.fn(async () => searchOf([PDF_HIT]));
  const onPreview = props.onPreview ?? vi.fn();
  render(
    <GhSkillFinder
      status={"status" in props ? props.status! : "ready"}
      failure={props.failure ?? null}
      search={search}
      selectedKey={props.selectedKey ?? null}
      onPreview={onPreview}
    />
  );
  fireEvent.click(screen.getByRole("button", { name: "Find on GitHub" }));
  return { search, onPreview };
}

function submit(query: string) {
  const field = screen.getByPlaceholderText("Search skills on GitHub");
  fireEvent.change(field, { target: { value: query } });
  fireEvent.submit(field.closest("form")!);
}

describe("GhSkillFinder", () => {
  it("is closed by default", () => {
    render(<GhSkillFinder status="ready" failure={null} search={vi.fn()} selectedKey={null} onPreview={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Find on GitHub" }).getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByPlaceholderText("Search skills on GitHub")).toBeNull();
  });

  const LINES: [GhStatus, string | null][] = [
    ["ready", null],
    ["not_installed", "Install the GitHub CLI (gh) to find and install skills."],
    ["no_skill_command", "This version of gh has no skill command. Update gh to get it."],
    ["not_signed_in", "Sign in to gh to search GitHub. Run gh auth login in Terminal."],
  ];
  it.each(LINES)("status %s draws its own ruled line", (status, line) => {
    open({ status });
    const field = screen.getByPlaceholderText("Search skills on GitHub") as HTMLInputElement;
    if (line === null) {
      expect(screen.queryByTestId("gh-finder-status")).toBeNull();
      expect(field.disabled).toBe(false);
    } else {
      expect(screen.getByTestId("gh-finder-status").textContent).toBe(line);
      expect(field.disabled).toBe(true);
    }
  });

  it("a get_gh_skills failure shows its line in place of a status", () => {
    open({ status: null, failure: "gh didn't finish in time. Check the skill before you try again." });
    expect(screen.getByTestId("gh-finder-status").textContent).toBe(
      "gh didn't finish in time. Check the skill before you try again."
    );
  });

  it("searches, shows pending, then each hit with its repo and stars", async () => {
    let answer: (v: ReturnType<typeof searchOf>) => void = () => {};
    const search = vi.fn(() => new Promise<ReturnType<typeof searchOf>>((r) => (answer = r)));
    open({ search });
    submit("pdf");
    expect(search).toHaveBeenCalledWith("pdf");
    expect(screen.getByText("Searching GitHub")).toBeTruthy();
    answer(searchOf([PDF_HIT, { ...PDF_HIT, repo: "someone/one", stars: 1 }]));
    await waitFor(() => expect(screen.getAllByTestId("gh-hit")).toHaveLength(2));
    const [first, second] = screen.getAllByTestId("gh-hit");
    expect(first.textContent).toContain("pdf");
    expect(first.textContent).toContain("SpaceZephyr/myskill");
    expect(first.textContent).toContain("342 stars");
    expect(first.textContent).toContain(PDF_HIT.description);
    expect(second.textContent).toContain("1 star");
    expect(second.textContent).not.toContain("1 stars");
  });

  it("an answer whose count is 0 is the empty line, named for the query", async () => {
    open({ search: vi.fn(async () => searchOf([])) });
    submit("nothing-here");
    await waitFor(() => expect(screen.getByText('No skills on GitHub match "nothing-here".')).toBeTruthy());
    expect(screen.queryAllByTestId("gh-hit")).toHaveLength(0);
  });

  it("the empty line follows the reply's count, not the length of its hits", async () => {
    open({ search: vi.fn(async () => ({ hits: [PDF_HIT], count: 0 })) });
    submit("pdf");
    await waitFor(() => expect(screen.getByText('No skills on GitHub match "pdf".')).toBeTruthy());
  });

  it("Preview makes the hit the inspector's subject", async () => {
    const { onPreview } = open();
    submit("pdf");
    await waitFor(() => screen.getByRole("button", { name: "Preview" }));
    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    expect(onPreview).toHaveBeenCalledWith(PDF_HIT);
  });

  it("a failed search renders the code's ruled line and no raw text", async () => {
    open({ search: vi.fn(async () => Promise.reject("refused_value")) });
    submit("-bad");
    await waitFor(() =>
      expect(
        screen.getByText(
          "Hanger won't pass that to gh. Use letters, numbers, dots, dashes and underscores, and don't start with a dash."
        )
      ).toBeTruthy()
    );

    cleanup();
    open({ search: vi.fn(async () => Promise.reject(new Error("raw stderr: token=abc"))) });
    submit("pdf");
    await waitFor(() => expect(screen.getByTestId("gh-finder-failure")).toBeTruthy());
    expect(screen.getByTestId("gh-finder-failure").textContent).not.toMatch(/raw|token|Error/);
  });
});
