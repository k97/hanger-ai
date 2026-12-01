import { PASTE_LIMIT_BYTES, type Dropped, type PasteRefusalCode, type PasteWarningCode } from "./pasteServer";
import { joinNames } from "./prose";
import { ADD_LINES, addRefusalLine } from "./switchCopy";

/**
 * The Add server screen's own strings (docs/plans/2026-12-01-add-server-redesign.md, 3.4, 4.3 and 7.6): what the
 * paste box says about text Hanger will not read, what the read-back card says about what it left out, and the
 * line under a field the judge refused. Each went through the humanizer pass. None names an engine, and none can
 * carry text the person pasted but a variable, header or field name. The lines for an engine's own limits are
 * `ADD_LINES`, in switchCopy.
 */

/** The line under the paste box for a paste Hanger will not read. An empty box says nothing. */
export const PASTE_REFUSAL_LINES: Record<PasteRefusalCode, string | null> = {
  empty: null,
  too_large: `This is too long to be one server. Hanger reads up to ${PASTE_LIMIT_BYTES / 1024} KiB.`,
  not_recognised: "Hanger reads a command, a URL or JSON. This is none of those.",
  json_unreadable: "Hanger can't read this as JSON. Check for a missing comma or quote.",
  json_no_server: "This JSON has no server in it. Hanger looks for a command or a URL.",
  several_servers: "This block holds more than one server. Paste one at a time.",
  both_launches: "This entry has both a command and a URL. A server has one.",
  format_toml: "Hanger doesn't read TOML yet. Paste the command or the JSON form.",
  format_yaml: "Hanger doesn't read YAML yet. Paste the command or the JSON form.",
  shell_syntax: "This line chains commands or uses shell syntax. Hanger needs the one command the server starts.",
  unterminated_quote: "This line has a quote that never closes.",
  url_unreadable: "Hanger can't read this URL.",
  url_scheme: "Hanger adds servers that run a command or sit at an http or https address.",
  link_unreadable: "Hanger can't read the settings in this install link.",
  installer_command: "That command installs a server with another tool. Paste the server's own command or URL.",
  editor_variable: "This uses a variable that only an editor fills in. Replace it with a path.",
  input_reference: ADD_LINES.input_reference({ engine: "", server: "" }),
};

/** The three chips under the box: a line that reads, a URL that reads, and the README block of the design. */
export const PASTE_EXAMPLES = {
  command: "npx -y @upstash/context7-mcp",
  url: "https://mcp.context7.com/mcp",
  json: `{
  "mcpServers": {
    "github": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-github@1.0.0"],
      "env": { "GITHUB_PERSONAL_ACCESS_TOKEN": "<your-token>" }
    }
  }
}`,
} as const;

/** What the reading left out. `name` is a variable, header or field name, never a value. */
export function droppedLine(d: Dropped): string {
  switch (d.kind) {
    case "env_value":
      return `You pasted a value for ${d.name}. Hanger kept the name and dropped the value.`;
    case "header_value":
      return `You pasted a value for the ${d.name} header. Hanger dropped it. Enter the shell variable that holds it.`;
    case "inline_env":
      return `Hanger kept ${d.name} and dropped the value you set before the command.`;
    case "default_value":
      return `${d.name} had a default value. Hanger kept the name and dropped the default.`;
    case "field":
      return `Hanger doesn't carry ${d.name}.`;
  }
}

/** The one warning the card shows. */
export function warningLine(code: PasteWarningCode): string {
  switch (code) {
    case "shell_wrapper":
      return "This runs a shell. Check the line above.";
    case "sse_inferred":
      return "This URL ends in /sse, so Hanger read it as an SSE server.";
    case "name_rewritten":
      return "Hanger changed the name to lowercase letters, digits, hyphens and underscores.";
    case "smart_dash":
      return "This has a long dash where a flag usually has two hyphens. Check the line above.";
    case "curly_quotes":
      return "Hanger read the curly quotes as straight ones.";
    case "split_command":
      return "Hanger split the command into a program and its arguments.";
    case "scope_ignored":
      return "Hanger ignored the scope in this line. Choose where to save it below.";
  }
}

export const HEAD_COMMAND = "Hanger read a command server.";
export const HEAD_URL = "Hanger read a remote server.";
export const NAME_REQUIRED = "Give the server a name.";
export const ENV_CAPTION = "The server reads this shell variable. Hanger never asks for its value.";

/** The field lines the judge's codes need beyond `ADD_LINES`: a secret-shaped name reads differently by field. */
export const FIELD_LINES = {
  secretVariable: "That looks like a secret, not a variable name. Put the secret in a shell variable and enter that variable's name.",
  secretHeader: "That looks like a secret, not a header name. Use the header's real name, and put the secret in a shell variable.",
  secretName: "That looks like a secret, not a server name. Use a short name for the server.",
  tooLong: "This is too long.",
} as const;

/**
 * The line under the field the judge named. `field` is one of its fixed spellings (`name`, `launch`, `env`,
 * `headers`, `env.<i>.key`, `env.<i>.var`, `header.<i>.name`, `header.<i>.var`); a code outside the add table reads
 * from the switch's.
 */
export function fieldLine(field: string, code: string): string {
  if (code === "input_too_large") return FIELD_LINES.tooLong;
  if (code === "secret_in_entry") {
    if (field === "name") return FIELD_LINES.secretName;
    if (field.startsWith("header.") && field.endsWith(".name")) return FIELD_LINES.secretHeader;
    if (field.startsWith("env.") || field.startsWith("header.")) return FIELD_LINES.secretVariable;
  }
  return addRefusalLine(code, { engine: "", server: "" });
}

// What the engine rows and the caption under them say (7.3, states 2, 5 and 10).
export const CHECKING = "Checking what each engine takes.";
export const CHECK_TIMEOUT = "Hanger couldn't check the engines.";
export const NO_ENGINE_IN_REPOSITORY = "No engine can take this server in this repository.";
export const NO_ENGINE = "No engine can take this server.";
export const CHOOSE_ENGINE = "Choose at least one engine.";
export const SAVE_IN_GLOBAL = "Save in Global";
/** Under the rows when the judge refused the entry itself: the field says what, and no engine is to blame. */
export const FIX_MARKED = "Fix what's marked above to add this server.";

/** `engines` are the ticked engines' names, in the order of the rows. */
export function addsToLine(engines: string[]): string {
  return `Adds to ${joinNames(engines)}.`;
}

// The result rows (7.3, states 7 and 8).
export const RESULT_LABEL = "Result";
export const ADDED = "Added";
export const NOT_ADDED = "Not added";
export const REMOVED = "Removed";
export const ADDING = "Adding…";
/** A write that ran and could not be read back: the server may or may not be there. */
export const NOT_CONFIRMED = "Not confirmed";

/**
 * Whether a refusal wrote nothing: any code the add table knows but `not_verified`, which is found after the
 * command ran. A code the table does not know is not claimed either way.
 */
export function wroteNothing(code: string): boolean {
  return Object.prototype.hasOwnProperty.call(ADD_LINES, code) && code !== "not_verified";
}

/**
 * What an engine's row says where the engine's own listing contradicts "working", under its tick before Add (an add
 * to every ticked engine closes the pane, so the result row alone would never show it) and on its result row when the
 * pane stays open on a partial add: Gemini CLI 0.71.1
 * lists a user-scope server as Disabled from any folder it doesn't trust, and Hanger can't know the folder the
 * person starts it in (docs/diagnostics/2026-12-02-add-server-live-checks.md, disagreement 1). A repository add
 * already needed the engine's trust, so it carries no note. `null` for every other row.
 */
export function addedNote(engineId: string, engineName: string, inRepository: boolean): string | null {
  return engineId === "gemini" && !inRepository ? `${engineName} lists this server as disabled in a folder it doesn't trust.` : null;
}

/** What was written and what was left alone, from the engines' names; `null` when no row is either. */
export function resultLine(added: string[], untouched: string[]): string | null {
  if (added.length > 0 && untouched.length > 0) return `Added to ${joinNames(added)}. Nothing was changed in ${joinNames(untouched)}.`;
  if (added.length > 0) return `Added to ${joinNames(added)}.`;
  if (untouched.length > 0) return `Nothing was changed in ${joinNames(untouched)}.`;
  return null;
}

// Copy to… (7.3, state 12): what is copied, and why the source could not be read, named as the source and no engine.
export const COPY = "Copy";
export function copyingLine(server: string): string {
  return `Copying ${server}`;
}

/**
 * Why `check_new_server` refused a copy as a whole: the source, not an engine, is what it could not take. The two
 * codes that name an engine in the add table are worded for the server being copied; the rest need no engine.
 */
export function copySourceLine(code: string): string {
  switch (code) {
    case "unparseable":
      return "Hanger couldn't read the config of the server being copied, or couldn't make sense of it. Check the file's permissions and contents, then try again.";
    case "no_entry_write":
      return "Hanger can't copy servers from where this one is declared yet.";
    case "not_found":
      return "Hanger can't find that server any more.";
    default:
      return addRefusalLine(code, { engine: "", server: "" });
  }
}
