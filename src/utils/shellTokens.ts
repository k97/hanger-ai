/**
 * Splits a pasted command line into words the way a POSIX shell would, and says when it would have done
 * something else: chained, piped, redirected, substituted or run over more than one line.
 *
 * Outside quotes, `;` `&` `|` `<` `>` a backtick, `$(` and a newline are syntax, so `&&`, `||` and `<<`
 * are too. Inside single or double quotes every character is a literal argument character, a newline
 * included. This is a courtesy and a consent aid, not a security boundary: Hanger passes arguments as an
 * argv array, and whether an engine starts the command through a shell is not known (plan, A4 item 7).
 */

export interface TokenResult {
  tokens: string[];
  /** The first thing that stops the line being one command, found left to right. */
  refusal: "shell_syntax" | "unterminated_quote" | null;
  /** A curly quote was read as a straight one. */
  curlyQuotes: boolean;
  /** A word began with an en or em dash where a flag was expected. It is not converted. */
  smartDash: boolean;
}

const SYNTAX = new Set([";", "&", "|", "<", ">", "`"]);
// A backslash outside quotes escapes only these (so `C:\tools\x` keeps its backslashes).
const ESCAPABLE = new Set([" ", "\t", "'", '"', "$", "`", "\\"]);
// Inside double quotes, the characters a backslash escapes; a backslash-newline is a continuation.
const DOUBLE_ESCAPABLE = new Set(['"', "\\", "$", "`"]);

export function tokenize(input: string): TokenResult {
  let curlyQuotes = false;
  const text = input
    .replace(/\r\n?/g, "\n")
    .replace(/[\u201c\u201d\u201e\u201f]/g, () => ((curlyQuotes = true), '"'))
    .replace(/[\u2018\u2019\u201a\u201b]/g, () => ((curlyQuotes = true), "'"));
  const tokens: string[] = [];
  let word = "";
  let inWord = false;
  const end = (refusal: TokenResult["refusal"]): TokenResult => ({
    tokens,
    refusal,
    curlyQuotes,
    smartDash: tokens.some((t) => t.startsWith("\u2013") || t.startsWith("\u2014")),
  });
  const flush = () => {
    if (inWord) tokens.push(word);
    word = "";
    inWord = false;
  };
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === "'") {
      const close = text.indexOf("'", i + 1);
      if (close < 0) return end("unterminated_quote");
      word += text.slice(i + 1, close);
      inWord = true;
      i = close + 1;
    } else if (c === '"') {
      inWord = true;
      i++;
      let closed = false;
      while (i < text.length) {
        const d = text[i];
        if (d === '"') {
          closed = true;
          i++;
          break;
        }
        if (d === "\\" && i + 1 < text.length && (DOUBLE_ESCAPABLE.has(text[i + 1]) || text[i + 1] === "\n")) {
          if (text[i + 1] !== "\n") word += text[i + 1];
          i += 2;
          continue;
        }
        word += d;
        i++;
      }
      if (!closed) return end("unterminated_quote");
    } else if (c === "\\") {
      const next = text[i + 1];
      if (next === "\n") {
        i += 2; // a continuation: the word goes on
      } else if (next !== undefined && ESCAPABLE.has(next)) {
        word += next;
        inWord = true;
        i += 2;
      } else {
        word += "\\";
        inWord = true;
        i++;
      }
    } else if (c === " " || c === "\t") {
      flush();
      i++;
    } else if (c === "\n" || SYNTAX.has(c) || (c === "$" && text[i + 1] === "(")) {
      return end("shell_syntax");
    } else {
      word += c;
      inWord = true;
      i++;
    }
  }
  flush();
  return end(null);
}
