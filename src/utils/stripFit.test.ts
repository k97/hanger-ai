import { readFileSync } from "node:fs";
import { describe, it, expect } from "vitest";

/**
 * Class-contract guard. happy-dom cannot measure layout (every width is 0 and
 * ResizeObserver never fires), so this pins the class contract only; the
 * geometry -- the Subagents tab reachable by scrolling the strip at 1024px
 * with the sidebar and inspector open -- is checked by screenshot.
 *
 * The contract: App's sideways-scrolling column is a size container, and the
 * strip's padded wrapper on both panes is capped at that container's width
 * (100cqw), so the tab list overflows inside itself instead of running under
 * the inspector inside a 520px column.
 */
const read = (p: string) => readFileSync(new URL(p, import.meta.url), "utf8");

describe("the category strip is capped at the visible main width", () => {
  it("App's scroll column is the size container", () => {
    expect(read("../App.tsx")).toMatch(/className="@container flex-1 min-h-0 overflow-x-auto"/);
  });
  it.each(["ProfilePane", "RepoPane"])("%s caps the strip's wrapper", (pane) => {
    expect(read(`../components/${pane}.tsx`)).toContain('className="px-[18px] pt-[18px] pb-3.5 max-w-[100cqw]"');
  });
});
