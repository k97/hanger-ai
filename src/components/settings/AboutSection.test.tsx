// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, screen, cleanup, waitFor, act } from "@testing-library/react";
import { getVersion } from "@tauri-apps/api/app";
import AboutSection from "./AboutSection";
import AiKeysPlaceholder from "./AiKeysPlaceholder";

vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn() }));

afterEach(cleanup);

describe("AboutSection", () => {
  // Braces matter: vitest runs a function returned from beforeEach as the test's cleanup,
  // and the mock itself is a function, so an arrow body would call getVersion after the test.
  beforeEach(() => {
    vi.mocked(getVersion).mockReset();
  });

  it("draws the version row once getVersion resolves", async () => {
    vi.mocked(getVersion).mockResolvedValue("0.9.2");
    render(<AboutSection />);
    expect(screen.getByRole("heading", { name: "About" })).toBeTruthy();
    expect(await screen.findByText("Version")).toBeTruthy();
    expect(screen.getByText("0.9.2")).toBeTruthy();
  });

  it("draws no row, and no message, when getVersion resolves empty", async () => {
    vi.mocked(getVersion).mockResolvedValue("");
    render(<AboutSection />);
    await act(async () => {});
    expect(screen.queryByText("Version")).toBeNull();
  });

  it("draws no row and raises no unhandled rejection when getVersion rejects", async () => {
    const unhandled = vi.fn();
    process.on("unhandledRejection", unhandled);
    vi.mocked(getVersion).mockRejectedValue(new Error("no ipc"));
    render(<AboutSection />);
    await waitFor(() => expect(getVersion).toHaveBeenCalled());
    await act(async () => {
      await new Promise((r) => setTimeout(r, 10));
    });
    process.off("unhandledRejection", unhandled);
    expect(screen.queryByText("Version")).toBeNull();
    expect(screen.queryByText(/error|failed|unavailable/i)).toBeNull();
    expect(unhandled).not.toHaveBeenCalled();
  });
});

describe("AiKeysPlaceholder", () => {
  it("says provider keys cannot be added in this build, and draws no control", () => {
    render(<AiKeysPlaceholder />);
    expect(screen.getByRole("heading", { name: "AI keys" })).toBeTruthy();
    expect(screen.getByText("AI provider keys can't be added in this build.")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
  });
});
