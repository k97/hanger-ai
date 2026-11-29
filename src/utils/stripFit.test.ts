import { readFileSync } from "node:fs";
import { describe, it, expect } from "vitest";

/**
 * Class-contract guard. happy-dom cannot measure layout (every width is 0 and
 * ResizeObserver never fires), so this pins the class contract only; the
 * geometry -- the Subagents tab reachable by scrolling the strip at 1024px
 * with the sidebar and inspector open -- is checked by screenshot.
 *
 * The contract: App publishes its sideways-scrolling column's visible width as
 * --main-visible, and both panes cap the strip's padded wrapper at it, so the
 * tab list overflows inside itself instead of running under the inspector
 * inside the 520px column. The column must NOT be a CSS container
 * (`@container` / container-type): that implies layout containment, which
 * makes it the containing block for position:fixed descendants, and
 * Tooltip.tsx draws `fixed` at viewport coordinates.
 */
const read = (p: string) => readFileSync(new URL(p, import.meta.url), "utf8");

describe("the category strip is capped at the visible main width", () => {
  it("App sets --main-visible on the scroll column, which is not a container", () => {
    const app = read("../App.tsx");
    expect(app).toContain("usePublishVisibleWidth()");
    expect(read("../hooks/usePublishVisibleWidth.ts")).toContain('setProperty("--main-visible"');
    expect(app).toContain('className="flex-1 min-h-0 overflow-x-auto"');
    expect(app).not.toMatch(/@container flex-1 min-h-0 overflow-x-auto/);
    expect(app).not.toMatch(/container-type|containerType/);
  });
  it.each(["ProfilePane", "RepoPane"])("%s caps the strip's wrapper", (pane) => {
    expect(read(`../components/${pane}.tsx`)).toContain(
      'className="px-[18px] pt-[18px] pb-3.5 max-w-[var(--main-visible,100%)]"',
    );
  });
});
