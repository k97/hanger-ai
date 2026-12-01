/**
 * Splits a pasted command line into words the way a POSIX shell would, and says when it would have done
 * something else: chained, piped, redirected or substituted. Stub: finds nothing, until the commit that
 * reads them.
 */

export interface TokenResult {
  tokens: string[];
  /** The first thing that stops the line being one command, found left to right. */
  refusal: "shell_syntax" | "unterminated_quote" | null;
  /** A curly quote was read as a straight one. */
  curlyQuotes: boolean;
  /** A word began with an en or em dash where a flag was expected. */
  smartDash: boolean;
}

/** Stub. */
export function tokenize(_text: string): TokenResult {
  return { tokens: [], refusal: null, curlyQuotes: false, smartDash: false };
}
