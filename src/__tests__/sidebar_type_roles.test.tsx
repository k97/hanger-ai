// @vitest-environment happy-dom
import { render, screen, cleanup } from "@testing-library/react";
import { describe, expect, it, afterEach, vi } from "vitest";
import Sidebar from "../components/Sidebar";
import ReviewSidebar from "../components/ReviewSidebar";
import DesignSystemSidebar from "../components/DesignSystemSidebar";
import type { CategoryCounts } from "../App";
import type { ReviewCounts } from "../utils/reviewIssues";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => null),
}));

afterEach(cleanup);

/* `type-roles.test.ts`'s line-anchored guard does not hold these three: a revert of Sidebar.tsx/ReviewSidebar.tsx/
 * DesignSystemSidebar.tsx's group-label site to the pre-migration
 * `text-micro font-medium text-ink-3` (dropping only `uppercase`) still
 * contains `text-ink-3` and `font-medium`, so the guard's substring match
 * keeps passing -- it only catches `uppercase` reappearing, not the size
 * and weight regressing with it. `groupLabelClass` is a module-local const
 * re-declared as `grpClass` in each file, so there is no shared identity to
 * assert on either; the only way to pin these three is to render each one
 * (fixtures per `grep -rl "ReviewSidebar\|DesignSystemSidebar\|<Sidebar"
 * src/__tests__ src/components/*.test.tsx`: Sidebar's are
 * container_rows.test.tsx's, DesignSystemSidebar's are
 * design_system_pane.test.tsx's; ReviewSidebar has no existing render, so
 * this constructs a minimal one from its props). Class-contract tests only,
 * not behaviour. */
describe("sidebar group labels — what `type-roles.test.ts`'s line-anchored guard cannot reach", () => {
  const assetCounts: CategoryCounts = {
    total: 3,
    byCategory: {
      skill: { total: 3, global: 3, project: 0 },
      tool: { total: 0, global: 0, project: 0 },
      rule: { total: 0, global: 0, project: 0 },
      subagent: { total: 0, global: 0, project: 0 },
    },
    engines: {},
  };

  const reviewCounts: ReviewCounts = {
    broken: 1,
    drifted: 2,
    duplicate: 4,
    parse: 8,
    secret: 0,
    unpinned: 0,
    signed_out: 0,
    settings_unreadable: 0,
    crossRepo: 0,
    total: 7,
  };

  function assertGroupLabel(el: Element | null) {
    expect(el).toBeTruthy();
    const classes = el!.className.split(" ");
    expect(classes).toContain("text-base-app");
    expect(classes).toContain("text-ink-3");
    expect(classes).not.toContain("uppercase");
    expect(classes).not.toContain("text-micro");
  }

  it("Sidebar's group label is body-size, receding, sentence case", () => {
    render(
      <Sidebar
        width={260}
        setWidth={() => {}}
        collapsed={false}
        setCollapsed={() => {}}
        selectedItem="profile"
        setSelectedItem={() => {}}
        inventory={null}
        assetCounts={assetCounts}
        detectedEngines={[]}
        linkedRepos={[]}
        loadLinkedRepos={async () => {}}
        setError={() => {}}
        onOpenSearch={() => {}}
      />
    );
    assertGroupLabel(screen.getByText("Scope"));
    // The global assets badge (sumGlobalAssets over `assetCounts`, the same
    // formula ProfilePane uses) is the one count on this sidebar; it reads
    // as a count, not a caption, so it takes text-small.
    const badge = screen.getByText("3");
    expect(badge.className.split(" ")).toContain("text-small");
  });

  it("ReviewSidebar's group label is body-size, receding, sentence case", () => {
    render(
      <ReviewSidebar
        width={260}
        setWidth={() => {}}
        collapsed={false}
        setCollapsed={() => {}}
        counts={reviewCounts}
        places={[]}
        kind={null}
        place={null}
        onSelectKind={() => {}}
        onSelectPlace={() => {}}
      />
    );
    assertGroupLabel(screen.getByText("Issues"));
    assertGroupLabel(screen.getByText("Where"));
    const tally = screen.getByText("Everything").nextElementSibling;
    expect(tally).toBeTruthy();
    expect(tally!.className.split(" ")).toContain("text-small");
    expect(tally!.textContent).toBe("7");
  });

  it("DesignSystemSidebar's group label is body-size, receding, sentence case", () => {
    render(
      <DesignSystemSidebar
        width={260}
        setWidth={() => {}}
        collapsed={false}
        setCollapsed={() => {}}
        section="colour"
        onSelectSection={() => {}}
      />
    );
    // The TOC grouped on 2026-08-28 (Foundations · Styles · Components);
    // every eyebrow wears the same group-label role the machine sidebar's do.
    assertGroupLabel(screen.getByText("Foundations"));
    assertGroupLabel(screen.getByText("Styles"));
    assertGroupLabel(screen.getByText("Components"));
  });
});
