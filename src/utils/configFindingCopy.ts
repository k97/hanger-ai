import type { ConfigFinding } from "../types/newServer";

/**
 * The lines for a `ConfigFinding`, from the P3 section of
 * `docs/plans/2026-11-28-naming-round.md`. The backend sends a detector's slug;
 * this table gives it a name a person can read, and an unknown slug falls back
 * to "a secret". The table must grow with `mcp/findings.rs`. No line names a
 * secret's value, and the unpinned finding names the runner, never the package.
 */
const PATTERN_NAMES: Record<string, string> = {
  "github-personal-access-token": "a GitHub personal access token",
  "github-fine-grained-token": "a GitHub fine-grained token",
  "gitlab-personal-access-token": "a GitLab personal access token",
  "api-key-sk": "a secret API key",
  "slack-token": "a Slack token",
  "aws-access-key-id": "an AWS access key ID",
  jwt: "a JSON web token",
  "private-key": "a private key",
};

function patternName(slug: string): string {
  return Object.prototype.hasOwnProperty.call(PATTERN_NAMES, slug) ? PATTERN_NAMES[slug] : "a secret";
}

/**
 * What is wrong with a plaintext secret. The form words an unpinned runner itself. `where` is what the entry
 * launches: `check_new_server` sends `launch` and `arg` as the kind of place a secret was found, not a name the
 * person gave anything, so those words are never printed; the line says a flag, an argument or a query parameter
 * in the command or the URL instead. Any other key is a real env or header name and is printed.
 */
export function secretProblem(f: ConfigFinding, where: "command" | "url" = "command"): string {
  if (f.key === "userinfo") return "The URL carries a password in plain text.";
  if (f.key === "url-username") return `The URL's username is ${patternName(f.pattern)}.`;
  const place = where === "url" ? "The URL" : "The command";
  if (f.key === "arg") return `An argument in the command holds what looks like ${patternName(f.pattern)} in plain text.`;
  if (f.key === "launch") {
    if (f.pattern === "sensitive-key-value") {
      return where === "url"
        ? "A query parameter in the URL is named like a secret and holds a literal value."
        : "A flag in the command is named like a secret and holds a literal value.";
    }
    return `${place} holds what looks like ${patternName(f.pattern)} in plain text.`;
  }
  if (f.pattern === "sensitive-key-value") return `${f.key} is named like a secret and holds a literal value.`;
  return `${f.key} holds what looks like ${patternName(f.pattern)} in plain text.`;
}

export const SECRET_FIX = "Move it into a shell variable and refer to the variable.";
export const UNPINNED_FIX = "Pin an exact version.";

/** The form's own line for an unpinned runner. */
export function unpinnedWarningLine(runner: string): string {
  return `${runner} isn't pinned to a version here, so each start can fetch a different release.`;
}
