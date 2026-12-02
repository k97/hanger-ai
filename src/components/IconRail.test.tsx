// @vitest-environment happy-dom
import { afterEach, describe, it, expect, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import IconRail from "./IconRail";
import { HomeIcon, MagnifyingGlassIcon } from "./icons";

const base = {
  needsReviewCount: 0,
  onSelectMachine: vi.fn(),
  onSelectLinkMap: vi.fn(),
  onSelectReview: vi.fn(),
  onSelectRecent: vi.fn(),
  onSelectPresets: vi.fn(),
  onSelectPlugins: vi.fn(),
  onOpenSearch: vi.fn(),
  onSelectSettings: vi.fn(),
};

afterEach(cleanup);

describe("IconRail Presets entry", () => {
  it("sits directly below Recent changes", () => {
    render(<IconRail {...base} active="machine" />);
    const recent = screen.getByLabelText("Recent changes");
    const buttons = Array.from(screen.getByTestId("icon-rail").querySelectorAll("button"));
    expect(buttons.indexOf(screen.getByLabelText("Presets") as HTMLButtonElement)).toBe(buttons.indexOf(recent as HTMLButtonElement) + 1);
  });

  it("is current only when active is presets", () => {
    const { rerender } = render(<IconRail {...base} active="machine" />);
    expect(screen.getByLabelText("Presets").getAttribute("aria-current")).toBeNull();
    rerender(<IconRail {...base} active="presets" />);
    expect(screen.getByLabelText("Presets").getAttribute("aria-current")).toBe("true");
    expect(screen.getByLabelText("Recent changes").getAttribute("aria-current")).toBeNull();
  });

  it("calls its handler on click", () => {
    const onSelectPresets = vi.fn();
    render(<IconRail {...base} onSelectPresets={onSelectPresets} active="machine" />);
    fireEvent.click(screen.getByLabelText("Presets"));
    expect(onSelectPresets).toHaveBeenCalledTimes(1);
  });
});

describe("IconRail Plugins entry", () => {
  it("is a place, directly after Link map and above the divider", () => {
    render(<IconRail {...base} active="machine" />);
    const buttons = Array.from(screen.getByTestId("icon-rail").querySelectorAll("button"));
    expect(buttons.indexOf(screen.getByLabelText("Plugins") as HTMLButtonElement)).toBe(
      buttons.indexOf(screen.getByLabelText("Link map") as HTMLButtonElement) + 1
    );
  });

  it("is current only when active is plugins", () => {
    const { rerender } = render(<IconRail {...base} active="machine" />);
    expect(screen.getByLabelText("Plugins").getAttribute("aria-current")).toBeNull();
    rerender(<IconRail {...base} active="plugins" />);
    expect(screen.getByLabelText("Plugins").getAttribute("aria-current")).toBe("true");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBeNull();
  });

  it("calls its handler on click", () => {
    const onSelectPlugins = vi.fn();
    render(<IconRail {...base} onSelectPlugins={onSelectPlugins} active="machine" />);
    fireEvent.click(screen.getByLabelText("Plugins"));
    expect(onSelectPlugins).toHaveBeenCalledTimes(1);
  });
});

describe("IconRail Search button", () => {
  const buttons = () => Array.from(screen.getByTestId("icon-rail").querySelectorAll("button"));

  it("sits beneath the mark and above the places", () => {
    render(<IconRail {...base} active="machine" />);
    const labels = buttons().map((b) => b.getAttribute("aria-label"));
    expect(labels.slice(0, 3)).toEqual(["Hanger", "Search", "My machine"]);
  });

  it("is an action, not a place: never current, whatever is active", () => {
    const { rerender } = render(<IconRail {...base} active="machine" />);
    expect(screen.getByLabelText("Search").getAttribute("aria-current")).toBeNull();
    rerender(<IconRail {...base} active="review" />);
    expect(screen.getByLabelText("Search").getAttribute("aria-current")).toBeNull();
  });

  it("calls its handler on click", () => {
    const onOpenSearch = vi.fn();
    render(<IconRail {...base} onOpenSearch={onOpenSearch} active="machine" />);
    fireEvent.click(screen.getByLabelText("Search"));
    expect(onOpenSearch).toHaveBeenCalledTimes(1);
  });

  it("is followed by the same divider the mark has", () => {
    render(<IconRail {...base} active="machine" />);
    const nav = screen.getByTestId("icon-rail");
    const dividers = Array.from(nav.querySelectorAll("div.h-px"));
    // The Tooltip wraps each button, so compare document order, not siblings.
    const search = screen.getByLabelText("Search");
    const machine = screen.getByLabelText("My machine");
    const between = dividers.filter(
      (d) => search.compareDocumentPosition(d) & Node.DOCUMENT_POSITION_FOLLOWING && d.compareDocumentPosition(machine) & Node.DOCUMENT_POSITION_FOLLOWING
    );
    expect(between).toHaveLength(1);
  });

  it("names its shortcut in the tooltip, two spaces between name and key", async () => {
    render(<IconRail {...base} active="machine" />);
    fireEvent.focus(screen.getByLabelText("Search"));
    // The tip's own text, not the button's aria-label: the tip is aria-hidden.
    expect((await screen.findByTestId("tooltip")).textContent).toBe("Search  ⌘K");
  });

  it("the Agent entry stays gone: the Ask bar replaced it", () => {
    render(<IconRail {...base} active="machine" />);
    expect(screen.queryByLabelText("Agent")).toBeNull();
  });
});

describe("IconRail glyphs", () => {
  const glyph = (label: string) => screen.getByLabelText(label).querySelector("svg")!.innerHTML;
  const drawn = (el: React.ReactElement) => render(el).container.querySelector("svg")!.innerHTML;

  it("My machine draws the home glyph and Search draws the magnifying glass", () => {
    render(<IconRail {...base} active="machine" />);
    const machine = glyph("My machine");
    const search = glyph("Search");
    cleanup();
    expect(machine).toBe(drawn(<HomeIcon size={16} aria-hidden="true" />));
    cleanup();
    expect(search).toBe(drawn(<MagnifyingGlassIcon size={16} aria-hidden="true" />));
  });
});
