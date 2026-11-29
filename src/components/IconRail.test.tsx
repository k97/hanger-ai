// @vitest-environment happy-dom
import { afterEach, describe, it, expect, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import IconRail from "./IconRail";
import { HomeIcon, ComputerDesktopIcon } from "./icons";

const base = {
  needsReviewCount: 0,
  onSelectMachine: vi.fn(),
  onSelectLinkMap: vi.fn(),
  onSelectReview: vi.fn(),
  onSelectRecent: vi.fn(),
  onSelectPresets: vi.fn(),
  onSelectPlugins: vi.fn(),
  onSelectAgent: vi.fn(),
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

describe("IconRail Agent entry", () => {
  it("is a place, directly after Plugins and above the divider", () => {
    render(<IconRail {...base} active="machine" />);
    const buttons = Array.from(screen.getByTestId("icon-rail").querySelectorAll("button"));
    expect(buttons.indexOf(screen.getByLabelText("Agent") as HTMLButtonElement)).toBe(
      buttons.indexOf(screen.getByLabelText("Plugins") as HTMLButtonElement) + 1
    );
  });

  it("is current only when active is agent", () => {
    const { rerender } = render(<IconRail {...base} active="machine" />);
    expect(screen.getByLabelText("Agent").getAttribute("aria-current")).toBeNull();
    rerender(<IconRail {...base} active="agent" />);
    expect(screen.getByLabelText("Agent").getAttribute("aria-current")).toBe("true");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBeNull();
  });

  it("calls its handler on click", () => {
    const onSelectAgent = vi.fn();
    render(<IconRail {...base} onSelectAgent={onSelectAgent} active="machine" />);
    fireEvent.click(screen.getByLabelText("Agent"));
    expect(onSelectAgent).toHaveBeenCalledTimes(1);
  });
});

describe("IconRail glyphs", () => {
  const glyph = (label: string) => screen.getByLabelText(label).querySelector("svg")!.innerHTML;
  const drawn = (el: React.ReactElement) => render(el).container.querySelector("svg")!.innerHTML;

  it("My machine draws the home glyph and Agent draws the desktop", () => {
    render(<IconRail {...base} active="machine" />);
    const machine = glyph("My machine");
    const agent = glyph("Agent");
    cleanup();
    expect(machine).toBe(drawn(<HomeIcon size={16} aria-hidden="true" />));
    cleanup();
    expect(agent).toBe(drawn(<ComputerDesktopIcon size={16} aria-hidden="true" />));
  });
});
