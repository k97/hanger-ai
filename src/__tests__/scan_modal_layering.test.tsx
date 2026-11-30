// @vitest-environment happy-dom
import * as fs from "fs";
import * as path from "path";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import OverviewHost from "../components/OverviewHost";

// The Promote modal sat inside <main>, which is `isolate`: its z-50 only ranked it among <main>'s own children, so the
// inspector column (a sibling) and the Ask layer painted over it, and the overview popover (portalled to body at z-50)
// stayed above it. happy-dom paints nothing, so these are source and class contracts; the stacking itself needs a
// capture of the real window with the inspector open.

afterEach(cleanup);
const read = (rel: string) => fs.readFileSync(path.resolve(__dirname, rel), "utf8");

describe("the Promote modal sits above everything the window draws", () => {
  it("is rendered outside <main>, where its stacking is not capped by main's isolated context", () => {
    const app = read("../App.tsx");
    const modal = app.indexOf("<SidebarScanModal");
    expect(modal).toBeGreaterThan(-1);
    expect(modal).toBeGreaterThan(app.indexOf("</main>"));
  });

  it("takes the same z step as the other full-window modals, above the popover's z-50 and the Ask card's z-20", () => {
    const modal = read("../components/SidebarScanModal.tsx");
    const picker = read("../components/EditorPicker.tsx");
    expect(/fixed inset-0 (z-\[\d+\])/.exec(modal)?.[1]).toBe("z-[100]");
    expect(/fixed inset-0 (z-\[\d+\])/.exec(picker)?.[1]).toBe("z-[100]");
  });
});

function Harness({ suspended }: { suspended: boolean }) {
  const [el, setEl] = useState<HTMLElement | null>(null);
  return (
    <div>
      <span ref={setEl} />
      <OverviewHost card={<div>Card</div>} capSlot={el} docked={false} hidden={false} suspended={suspended} />
    </div>
  );
}

describe("opening the modal puts the overview popover away", () => {
  it("closes an open popover when the host is suspended, and does not reopen it afterwards", () => {
    const { rerender } = render(<Harness suspended={false} />);
    fireEvent.click(screen.getByRole("button", { name: /overview/ }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    rerender(<Harness suspended />);
    expect(screen.queryByRole("dialog")).toBeNull();
    rerender(<Harness suspended={false} />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
