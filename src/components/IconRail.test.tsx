// @vitest-environment happy-dom
import { afterEach, describe, it, expect, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import IconRail from "./IconRail";

const base = {
  needsReviewCount: 0,
  onSelectMachine: vi.fn(),
  onSelectLinkMap: vi.fn(),
  onSelectReview: vi.fn(),
  onSelectRecent: vi.fn(),
  onSelectPresets: vi.fn(),
  onOpenSearch: vi.fn(),
  onOpenSettings: vi.fn(),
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
