import { describe, it, expect } from "vitest";
import { secretProblem } from "./configFindingCopy";
import type { ConfigFinding } from "../types/newServer";

/**
 * `check_new_server` sends a finding's `key` as the kind of place it was (`arg`, `launch`, `userinfo`,
 * `url-username`, a runner), never the text the person sent. Those words are the judge's, not the person's: a line
 * that prints one ("launch is named like a secret") leaks an internal key into prose.
 */

const finding = (key: string, pattern: string): ConfigFinding => ({ check: "plaintext_secret", key, pattern });

describe("secretProblem names the place, never the key", () => {
  it("a sensitive flag or query parameter says where it was found", () => {
    expect(secretProblem(finding("launch", "sensitive-key-value"), "command")).toBe(
      "A flag in the command is named like a secret and holds a literal value.",
    );
    expect(secretProblem(finding("launch", "sensitive-key-value"), "url")).toBe(
      "A query parameter in the URL is named like a secret and holds a literal value.",
    );
  });

  it("a secret in a flag's value, or a positional argument, names the command or the URL", () => {
    expect(secretProblem(finding("launch", "github-personal-access-token"), "command")).toBe(
      "The command holds what looks like a GitHub personal access token in plain text.",
    );
    expect(secretProblem(finding("launch", "github-personal-access-token"), "url")).toBe(
      "The URL holds what looks like a GitHub personal access token in plain text.",
    );
    expect(secretProblem(finding("arg", "api-key-sk"), "command")).toBe(
      "An argument in the command holds what looks like a secret API key in plain text.",
    );
  });

  it("no line prints launch or arg as a word", () => {
    for (const key of ["launch", "arg"]) {
      for (const pattern of ["sensitive-key-value", "jwt", "unknown-slug"]) {
        for (const where of ["command", "url"] as const) {
          expect(secretProblem(finding(key, pattern), where), `${key} ${pattern} ${where}`).not.toMatch(/\b(launch|arg)\b/);
        }
      }
    }
  });

  it("the URL's own parts and a real env or header name read as before", () => {
    expect(secretProblem(finding("userinfo", "sensitive-key-value"), "url")).toBe("The URL carries a password in plain text.");
    expect(secretProblem(finding("url-username", "jwt"), "url")).toBe("The URL's username is a JSON web token.");
    expect(secretProblem(finding("GITHUB_TOKEN", "sensitive-key-value"), "command")).toBe(
      "GITHUB_TOKEN is named like a secret and holds a literal value.",
    );
  });
});
