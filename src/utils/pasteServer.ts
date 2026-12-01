/**
 * Reads pasted text into a `NewServer` for the Add server screen
 * (docs/plans/2026-12-01-add-server-redesign.md, section 3).
 *
 * A reading is a proposal. The Rust judge (`check_new_server`) has the last word, and this reader holds no
 * secret rule for values: every literal env or header value, the default of `${NAME:-default}` and the
 * value of an `-e NAME=value` or `--env NAME=value` anywhere in a docker, podman, nerdctl or finch launch (in a
 * command line, a CLI line or a JSON entry's args) is
 * dropped whether or not it looks secret, so none of them leaves this module. What it keeps is the name of
 * a variable, a header or a field. A secret passed some other way in an argument or a URL is not this
 * reader's to find: it reaches the judge, which refuses a credential-shaped one. It never throws on a
 * paste, and it never builds a link.
 */

import type { EnvRef, HeaderRef, NewServer, UrlTransport } from "../types/newServer";
import { tokenize } from "./shellTokens";

/** What the text was. */
export type PasteShape = "command" | "url" | "json" | "cli" | "link";

/** Where the name came from. `none` leaves Name required and Add off. */
export type NameFrom = "pasted" | "argument" | "package" | "host" | "path" | "none";

/**
 * What the reading left out. `name` is a variable, header or field NAME, never a value.
 * `inline_env` is `NAME=value` before a command; `default_value` is the default of `${NAME:-default}`.
 */
export type DroppedKind = "env_value" | "header_value" | "inline_env" | "default_value" | "field";
export interface Dropped {
  kind: DroppedKind;
  name: string;
}

/** In the order the card draws them: at most one is shown. `scope_ignored` is a CLI line's `--scope`. */
export type PasteWarningCode =
  | "shell_wrapper"
  | "sse_inferred"
  | "name_rewritten"
  | "smart_dash"
  | "curly_quotes"
  | "split_command"
  | "scope_ignored";
export interface PasteWarning {
  code: PasteWarningCode;
}
const WARNING_ORDER: PasteWarningCode[] = [
  "shell_wrapper",
  "sse_inferred",
  "name_rewritten",
  "smart_dash",
  "curly_quotes",
  "split_command",
  "scope_ignored",
];

export interface PasteReading {
  shape: PasteShape;
  /** References only: a literal env or header value is never in it. */
  server: NewServer;
  nameFrom: NameFrom;
  dropped: Dropped[];
  warnings: PasteWarning[];
}

/** The pastes Hanger will not read. The line for each is written with the screen. */
export const PASTE_REFUSAL_CODES = [
  "empty",
  "too_large",
  "not_recognised",
  "json_unreadable",
  "json_no_server",
  "several_servers",
  "both_launches",
  "format_toml",
  "format_yaml",
  "shell_syntax",
  "unterminated_quote",
  "url_unreadable",
  "url_scheme",
  "link_unreadable",
  "installer_command",
  "editor_variable",
  "input_reference",
] as const;
export type PasteRefusalCode = (typeof PASTE_REFUSAL_CODES)[number];

export type PasteResult = { ok: true; reading: PasteReading } | { ok: false; refusal: { code: PasteRefusalCode } };

/** The most a paste may be, in UTF-8 bytes. The text box refuses more before it keeps it. */
export const PASTE_LIMIT_BYTES = 64 * 1024;

// A JSON document nested deeper than any entry is refused before `JSON.parse` can be asked to recurse.
const JSON_DEPTH_LIMIT = 64;

class Refusal extends Error {
  constructor(readonly code: PasteRefusalCode) {
    super(code);
  }
}
const refuse = (code: PasteRefusalCode): never => {
  throw new Refusal(code);
};

/** What a reading collects on the way. */
interface Acc {
  dropped: Dropped[];
  warnings: Set<PasteWarningCode>;
}

/** The arguments of a command launch; the one place this reader reads them off a built `NewServer`. */
const argsOf = (launch: NewServer["launch"]): string[] => (launch.kind === "command" ? launch.args : []);
const own = (o: object, key: string): boolean => Object.prototype.hasOwnProperty.call(o, key);
const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

// --- names ------------------------------------------------------------------------------------------

const NAME_MAX = 64;

/**
 * A name the add path accepts, made from `raw`, or `null` when nothing is left: the same steps as the Rust
 * `normalise_name`, and both read `src-tauri/tests/fixtures/name_vectors.json`. ASCII lowercase only,
 * every other character a hyphen, runs of hyphens one, leading hyphens and underscores cut, 64 at most,
 * and nothing for an empty result, `constructor` or `prototype`. Iterates by code point.
 */
export function suggestName(raw: string): string | null {
  let mapped = "";
  for (const ch of raw) {
    let c = ch >= "A" && ch <= "Z" ? ch.toLowerCase() : ch;
    if (!((c >= "a" && c <= "z") || (c >= "0" && c <= "9") || c === "_")) c = "-";
    if (c === "-" && mapped.endsWith("-")) continue;
    mapped += c;
  }
  const name = mapped.replace(/^[-_]+/, "").slice(0, NAME_MAX);
  return name === "" || name === "constructor" || name === "prototype" ? null : name;
}

/** The last path segment, split on either separator, without its extension. */
function baseName(path: string): string {
  const last = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  return last.replace(/^(.+)\.[A-Za-z0-9]{1,4}$/, "$1");
}

/**
 * `@upstash/context7-mcp` is `context7`: the scope, a version, a leading `mcp-server-` or `server-` and a
 * trailing `-mcp-server`, `-mcp` or `-server` go. If nothing is left the package is kept as it was.
 */
function packageName(spec: string): string {
  let s = spec;
  if (s.startsWith("@")) {
    const slash = s.indexOf("/");
    s = slash >= 0 ? s.slice(slash + 1) : s.slice(1);
  }
  s = s.split(/[@=<>~![]/)[0];
  const stripped = s
    .replace(/^(mcp-server-|server-)/, "")
    .replace(/(-mcp-server|-mcp|-server)$/, "");
  return stripped === "" ? s : stripped;
}

/** An image's last path segment without its tag or digest. */
function imageName(image: string): string {
  const noDigest = image.split("@")[0];
  const last = noDigest.split("/").pop() ?? noDigest;
  return last.split(":")[0];
}

/**
 * The URL host as a name: `mcp.context7.com` is `context7`. Drops `www.`, `mcp.` and `api.`, then the
 * registrable suffix.
 * shortcut: drops the last label, or the last two when they look like `co.uk`; no public-suffix list,
 * upgrade if a real host comes out wrong.
 */
function hostName(host: string): string | null {
  let h = host.toLowerCase();
  for (let more = true; more; ) {
    more = false;
    for (const prefix of ["www.", "mcp.", "api."]) {
      if (h.startsWith(prefix) && h.length > prefix.length) {
        h = h.slice(prefix.length);
        more = true;
      }
    }
  }
  if (/^[\d.]+$/.test(h) || h.includes(":")) return null; // an address names nothing
  const labels = h.split(".");
  if (labels.length === 1) return labels[0];
  const secondLevel = /^(co|com|org|net|gov|ac|edu)$/.test(labels[labels.length - 2]) && /^[a-z]{2}$/.test(labels[labels.length - 1]);
  const keep = labels.slice(0, labels.length - (secondLevel && labels.length >= 3 ? 2 : 1));
  return keep[keep.length - 1] || null;
}

interface NameFound {
  raw: string;
  from: NameFrom;
}

const DASHES = /^[-–—]/;

/** Skip the flags, find the first word. Dashes of every kind count as a flag, so a smart dash is skipped. */
function firstWord(args: string[], skip: Set<string> = new Set()): string | undefined {
  for (let i = 0; i < args.length; i++) {
    if (skip.has(args[i])) {
      i++;
    } else if (!DASHES.test(args[i])) {
      return args[i];
    }
  }
  return undefined;
}

// Only for suggesting a name (which word is the image): a wrong guess changes the suggestion, never what is
// kept or dropped. The env rule below does not use it.
const DOCKER_VALUE_FLAGS = new Set([
  "-e", "--env", "-v", "--volume", "-p", "--publish", "--name", "--network", "--net", "-w", "--workdir", "-u", "--user",
  "--entrypoint", "--mount", "--platform", "-l", "--label", "--add-host", "--env-file", "--memory", "-m", "--cpus",
  "--restart", "--pull", "--hostname", "-h",
]);

/** The word the command runs: a package, an image, a script or the command itself. */
function nameOfCommand(command: string, args: string[]): NameFound | null {
  const base = baseName(command).toLowerCase();
  const pkg = (spec: string | undefined): NameFound | null => (spec === undefined ? null : { raw: packageName(spec), from: "package" });
  switch (base) {
    case "npx":
    case "bunx":
      return pkg(firstWord(args, new Set(["-p", "--package"])));
    case "pnpm":
    case "yarn":
      return args[0] === "dlx" || args[0] === "exec" ? pkg(firstWord(args.slice(1))) : { raw: baseName(command), from: "path" };
    case "bun":
      return args[0] === "x" ? pkg(firstWord(args.slice(1))) : { raw: baseName(command), from: "path" };
    case "uvx":
      return pkg(firstWord(args, new Set(["--from", "--with", "-p", "--python"])));
    case "pipx":
      return args[0] === "run" ? pkg(firstWord(args.slice(1))) : { raw: baseName(command), from: "path" };
    case "uv":
      return args[0] === "tool" && args[1] === "run" ? pkg(firstWord(args.slice(2))) : { raw: baseName(command), from: "path" };
    case "docker":
    case "podman": {
      const image = dockerImage(args);
      return image === undefined ? null : { raw: imageName(image), from: "package" };
    }
    case "python":
    case "python3":
    case "py":
    case "node":
    case "deno":
    case "ruby":
    case "java": {
      const module = args.indexOf("-m");
      if (module >= 0 && args[module + 1]) return { raw: packageName(args[module + 1]), from: "package" };
      const script = firstWord(args);
      return script === undefined ? { raw: base, from: "path" } : { raw: baseName(script), from: "path" };
    }
    default:
      return { raw: baseName(command), from: "path" };
  }
}

/** The image of `docker run`: the first word after `run` that is not a flag or a flag's value. */
function dockerImage(args: string[]): string | undefined {
  const run = args.indexOf("run");
  if (run < 0) return undefined;
  for (let i = run + 1; i < args.length; i++) {
    const a = args[i];
    if (a.startsWith("-")) {
      if (DOCKER_VALUE_FLAGS.has(a)) i++;
    } else {
      return a;
    }
  }
  return undefined;
}

// --- references and literals ------------------------------------------------------------------------

interface Ref {
  name: string;
  /** A non-empty default was written after `:-`. */
  defaultDropped: boolean;
}

/**
 * A value that is a reference to a shell variable, as `entry::reference` reads one: `${NAME}`,
 * `${NAME:-}`, `${env:NAME}` and a bare upper-case `$NAME`; and `${NAME:-default}`, which keeps `NAME`
 * and drops the default. Anything else is a literal.
 */
function refOf(value: string): Ref | null {
  const v = value.trim();
  let m = /^\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-)?\}$/.exec(v) ?? /^\$\{env:([A-Za-z_][A-Za-z0-9_]*)\}$/.exec(v);
  if (m) return { name: m[1], defaultDropped: false };
  m = /^\$\{([A-Za-z_][A-Za-z0-9_]*):-[\s\S]+\}$/.exec(v);
  if (m) return { name: m[1], defaultDropped: true };
  m = /^\$([A-Z_][A-Z0-9_]*)$/.exec(v);
  return m ? { name: m[1], defaultDropped: false } : null;
}

/** An env pair: a reference keeps its variable; a literal is dropped and the variable is the key. */
function envRef(key: string, value: string, acc: Acc, literal: DroppedKind = "env_value"): EnvRef {
  const ref = refOf(value);
  if (ref) {
    if (ref.defaultDropped) acc.dropped.push({ kind: "default_value", name: ref.name });
    return { key, var: ref.name };
  }
  acc.dropped.push({ kind: literal, name: key });
  return { key, var: key };
}

/**
 * A header pair. `Authorization: Bearer <x>` is a Bearer header whose variable is `x` when that is a
 * reference. A literal has no valid default (`X-API-Key` is not a variable name): `var` stays empty, the
 * value is dropped, and Add stays off until the person fills it.
 */
function headerRef(name: string, value: string, acc: Acc): HeaderRef {
  const bearer = name.toLowerCase() === "authorization" ? /^bearer\s+([\s\S]*)$/i.exec(value.trim()) : null;
  const ref = refOf(bearer ? bearer[1] : value);
  if (ref?.defaultDropped) acc.dropped.push({ kind: "default_value", name: ref.name });
  if (!ref) acc.dropped.push({ kind: "header_value", name });
  return { name, var: ref?.name ?? "", scheme: bearer ? "bearer" : "raw" };
}

const INPUT_REFERENCE = /\$\{input:/;
const EDITOR_VARIABLE =
  /\$\{(workspaceFolder|workspaceRoot|workspaceFolderBasename|userHome|cwd|pathSeparator|fileDirname|file|relativeFile|fileBasename|lineNumber|selectedText|execPath|\/)(:[^}]*)?\}/;

/** Refuse a variable only an editor fills in, wherever the text sits. */
function refuseEditorText(...texts: string[]): void {
  for (const t of texts) {
    if (INPUT_REFERENCE.test(t)) refuse("input_reference");
    if (EDITOR_VARIABLE.test(t)) refuse("editor_variable");
  }
}

// --- the entry --------------------------------------------------------------------------------------

const SHELLS = new Set(["sh", "bash", "zsh", "fish", "cmd", "powershell", "pwsh"]);
const SHELL_FLAGS = new Set(["-c", "/c", "-command"]);

/** Everything the reading is built from, before the name is settled. */
interface Parts {
  shape: PasteShape;
  launch: NewServer["launch"];
  env: EnvRef[];
  headers: HeaderRef[];
  /** The name as pasted, with where it came from; or none, and one is derived. */
  name: NameFound | null;
}

function finish(parts: Parts, acc: Acc): PasteResult {
  let found = parts.name;
  if (!found) {
    const l = parts.launch;
    if (l.kind === "command") found = nameOfCommand(l.command, argsOf(l));
    else {
      const host = hostOf(l.url);
      found = host === null ? null : { raw: host, from: "host" };
    }
  }
  let name = "";
  let nameFrom: NameFrom = "none";
  if (found) {
    const suggested = suggestName(found.raw);
    if (suggested !== null) {
      name = suggested;
      nameFrom = found.from;
      if ((found.from === "pasted" || found.from === "argument") && suggested !== found.raw) acc.warnings.add("name_rewritten");
    }
  }
  if (parts.launch.kind === "command") {
    const l = parts.launch;
    const argv = argsOf(l);
    if (SHELLS.has(baseName(l.command).toLowerCase()) && argv.some((a) => SHELL_FLAGS.has(a.toLowerCase()))) acc.warnings.add("shell_wrapper");
    if ([l.command, ...argv].some((t) => /^[–—]/.test(t))) acc.warnings.add("smart_dash");
  }
  const server: NewServer = { name, launch: parts.launch, env: parts.env, headers: parts.headers };
  return {
    ok: true,
    reading: {
      shape: parts.shape,
      server,
      nameFrom,
      dropped: acc.dropped,
      warnings: WARNING_ORDER.filter((code) => acc.warnings.has(code)).map((code) => ({ code })),
    },
  };
}

function hostOf(url: string): string | null {
  try {
    return hostName(new URL(url).hostname);
  } catch {
    return null;
  }
}

/** An http or https address and nothing else; the transport is SSE only when it says so or the path does. */
function urlLaunch(url: string, explicit: "sse" | "streamable-http" | null, acc: Acc): NewServer["launch"] {
  const scheme = /^([A-Za-z][A-Za-z0-9+.-]*):/.exec(url)?.[1]?.toLowerCase();
  if (scheme !== "http" && scheme !== "https") return refuse(scheme ? "url_scheme" : "url_unreadable");
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return refuse("url_unreadable");
  }
  let transport: UrlTransport = explicit ?? "streamable-http";
  if (explicit === null && /\/sse\/?$/i.test(parsed.pathname)) {
    transport = "sse";
    acc.warnings.add("sse_inferred");
  }
  return { kind: "url", url, transport };
}

const URL_KEYS = ["url", "serverUrl", "httpUrl"];
const ENTRY_KEYS = new Set(["command", "args", "env", "url", "serverUrl", "httpUrl", "type", "transport", "headers", "name"]);

function textOf(v: unknown): string {
  if (typeof v === "string") return v;
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  return refuse("json_unreadable");
}

/** One server entry as JSON spells it (Claude Desktop, Cursor, VS Code, Zed, Windsurf, Gemini and the rest). */
function readEntry(entry: unknown, key: NameFound | null, shape: PasteShape, acc: Acc): PasteResult {
  if (!isObject(entry)) return refuse("json_no_server");
  const command = own(entry, "command") ? entry.command : undefined;
  if (command !== undefined && typeof command !== "string") return refuse("json_no_server");
  const urlKey = URL_KEYS.find((k) => own(entry, k) && typeof entry[k] === "string");
  const url = urlKey ? (entry[urlKey] as string) : undefined;
  if (command !== undefined && url !== undefined) return refuse("both_launches");
  if (command === undefined && url === undefined) return refuse("json_no_server");

  const kind = String(own(entry, "type") ? entry.type : own(entry, "transport") ? entry.transport : "").toLowerCase();
  if (kind === "ws" || kind === "wss" || kind === "websocket") return refuse("url_scheme");
  const explicit = kind === "sse" ? "sse" : kind === "http" || kind === "streamable-http" || kind === "streamablehttp" ? "streamable-http" : null;

  const env: EnvRef[] = [];
  if (own(entry, "env")) {
    if (!isObject(entry.env)) return refuse("json_unreadable");
    for (const k of Object.keys(entry.env)) {
      const v = entry.env[k];
      refuseEditorText(typeof v === "string" ? v : "");
      env.push(typeof v === "string" ? envRef(k, v, acc) : envRef(k, "", acc));
    }
  }
  const headers: HeaderRef[] = [];
  if (own(entry, "headers")) {
    if (!isObject(entry.headers)) return refuse("json_unreadable");
    for (const k of Object.keys(entry.headers)) {
      const v = entry.headers[k];
      refuseEditorText(typeof v === "string" ? v : "");
      headers.push(headerRef(k, typeof v === "string" ? v : "", acc));
    }
  }
  for (const k of Object.keys(entry)) if (!ENTRY_KEYS.has(k)) acc.dropped.push({ kind: "field", name: k });

  let launch: NewServer["launch"];
  if (command !== undefined) {
    let args: string[] = [];
    const listed = own(entry, "args") ? entry.args : undefined;
    if (listed !== undefined) {
      if (!Array.isArray(listed)) return refuse("json_unreadable");
      args = listed.map(textOf);
    }
    let cmd = command;
    if (args.length === 0 && /\s/.test(cmd.trim()) && !cmd.startsWith("/") && !/^[A-Za-z]:[\\/]/.test(cmd)) {
      const split = tokenize(cmd);
      if (split.refusal) return refuse(split.refusal);
      if (split.tokens.length === 0) return refuse("json_no_server");
      [cmd, ...args] = split.tokens;
      acc.warnings.add("split_command");
    }
    refuseEditorText(cmd, ...args);
    launch = { kind: "command", command: cmd, args: dockerEnv(cmd, args, env, acc) };
  } else {
    refuseEditorText(url as string);
    launch = urlLaunch(url as string, explicit, acc);
  }
  const own_name = typeof entry.name === "string" ? { raw: entry.name, from: "pasted" as const } : null;
  return finish({ shape, launch, env, headers, name: key ?? own_name }, acc);
}

/** A parsed JSON document: a wrapper around one server, or one server. */
function readDocument(doc: unknown, shape: PasteShape, name: NameFound | null, acc: Acc): PasteResult {
  if (!isObject(doc)) return refuse("json_no_server");
  for (const wrapper of ["mcpServers", "servers", "context_servers"]) {
    if (own(doc, wrapper) && isObject(doc[wrapper])) {
      const servers = doc[wrapper] as Record<string, unknown>;
      const keys = Object.keys(servers);
      if (keys.length === 0) return refuse("json_no_server");
      if (keys.length > 1) return refuse("several_servers");
      return readEntry(servers[keys[0]], name ?? { raw: keys[0], from: "pasted" }, shape, acc);
    }
  }
  return readEntry(doc, name, shape, acc);
}

/** `JSON.parse`, after refusing what is nested deeper than an entry can be. Never throws. */
function parseJson(text: string): unknown {
  let depth = 0;
  let inString = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (inString) {
      if (c === "\\") i++;
      else if (c === '"') inString = false;
    } else if (c === '"') {
      inString = true;
    } else if (c === "{" || c === "[") {
      if (++depth > JSON_DEPTH_LIMIT) return refuse("json_unreadable");
    } else if (c === "}" || c === "]") {
      depth--;
    }
  }
  try {
    return JSON.parse(text);
  } catch {
    return refuse("json_unreadable");
  }
}

// --- command lines ----------------------------------------------------------------------------------

/** How a word of a container launch carries an environment pair, if it does (the Rust `env_flag`). */
type EnvFlag = { kind: "next" } | { kind: "inline"; prefix: string; pair: string } | null;

/**
 * A single-dash word is an env flag when it is zero or more of `i t d q P` and then `e`; the pair is what
 * follows (a leading `=` kept in the prefix), or the next word when nothing does. A joined pair needs an `=`,
 * so a word such as `-env` is not read as the variable `nv`. The same rule as the judge's `env_flag`, and
 * `docker_env_cases.json` is the one table of layouts both read.
 */
function envFlag(word: string): EnvFlag {
  if (word === "--env") return { kind: "next" };
  if (word.startsWith("--env=")) return { kind: "inline", prefix: "--env=", pair: word.slice(6) };
  const m = /^-([itdqP]*)e([\s\S]*)$/.exec(word);
  if (!m) return null;
  if (m[2] === "") return { kind: "next" };
  if (!m[2].includes("=")) return null;
  const eq = m[2].startsWith("=") ? 1 : 0;
  return { kind: "inline", prefix: `-${m[1]}e${m[2].slice(0, eq)}`, pair: m[2].slice(eq) };
}

const CONTAINER_COMMANDS = new Set(["docker", "podman", "nerdctl", "finch"]);

/**
 * `docker run -e NAME=value img`: the value goes, `-e NAME` stays, and NAME is passed from the environment.
 * Every env flag in the launch is read, wherever it sits, as the judge reads it: this reader does not look
 * for the subcommand or the image, so a flag it has never heard of cannot hide a pair.
 */
function dockerEnv(command: string, args: string[], env: EnvRef[], acc: Acc): string[] {
  if (!CONTAINER_COMMANDS.has(baseName(command).toLowerCase())) return args;
  const out = [...args];
  const take = (spec: string): string => {
    const eq = spec.indexOf("=");
    if (eq < 0) {
      if (!env.some((e) => e.key === spec)) env.push({ key: spec, var: spec });
      return spec;
    }
    const key = spec.slice(0, eq);
    const ref = envRef(key, spec.slice(eq + 1), acc);
    if (!env.some((e) => e.key === key)) env.push(ref);
    return key;
  };
  for (let i = 0; i < out.length; i++) {
    const flag = envFlag(out[i]);
    if (flag === null) continue;
    if (flag.kind === "inline") {
      out[i] = flag.prefix + take(flag.pair);
    } else if (i + 1 < out.length && !out[i + 1].startsWith("-")) {
      out[i + 1] = take(out[i + 1]);
      i++;
    }
  }
  return out;
}

const ENV_WORD = /^([A-Za-z_][A-Za-z0-9_]*)=([\s\S]*)$/;

function readCommandLine(body: string, acc: Acc): PasteResult {
  const t = tokenize(body);
  if (t.refusal) return refuse(t.refusal);
  if (t.curlyQuotes) acc.warnings.add("curly_quotes");
  const words = [...t.tokens];
  const env: EnvRef[] = [];
  // Leading `NAME=value` words are inline env: the value is dropped and the name kept.
  while (words.length > 0) {
    const m = ENV_WORD.exec(words[0]);
    if (!m) break;
    const pair = envRef(m[1], m[2], acc, "inline_env");
    if (!env.some((e) => e.key === pair.key)) env.push(pair);
    words.shift();
  }
  if (words.length === 0) return refuse("not_recognised");
  const [command, ...rest] = words;
  refuseEditorText(command, ...rest);
  const args = dockerEnv(command, rest, env, acc);
  return finish({ shape: "command", launch: { kind: "command", command, args }, env, headers: [], name: null }, acc);
}

// --- CLI lines --------------------------------------------------------------------------------------

const CLI_VALUE_FLAGS = new Set([
  "--transport", "-t", "--scope", "-s", "-e", "--env", "-H", "--header", "--url", "--bearer-token-env-var",
  "--cwd", "--timeout", "--description", "--include-tools", "--exclude-tools",
]);

function readCli(body: string, acc: Acc): PasteResult {
  const t = tokenize(body);
  if (t.refusal) return refuse(t.refusal);
  if (t.curlyQuotes) acc.warnings.add("curly_quotes");
  const w = t.tokens;
  const add = w[0] === "code" || w[0] === "code-insiders" ? 2 : 3;
  const isJsonForm = w[0] === "claude" && w[2] === "add-json";
  if (w[0] === "code" || w[0] === "code-insiders") {
    const json = w[2];
    if (json === undefined) return refuse("json_no_server");
    return readDocument(parseJson(json), "cli", null, acc);
  }

  let transport: string | null = null;
  let flagUrl: string | undefined;
  const env: EnvRef[] = [];
  const headers: HeaderRef[] = [];
  const positional: string[] = [];
  let rest: string[] = [];
  for (let i = add; i < w.length; i++) {
    const tok = w[i];
    // After a command, everything is its arguments (`gemini mcp add fetch npx -y pkg`); after a URL or a
    // JSON entry, flags may still follow (`... https://x/mcp -H "Name: value"`).
    if (!isJsonForm && positional.length >= 2 && !/^https?:\/\//i.test(positional[1])) {
      rest = w.slice(i);
      break;
    }
    if (tok === "--") {
      rest = w.slice(i + 1);
      break;
    }
    if (tok.startsWith("-") && tok.length > 1) {
      const eq = tok.indexOf("=");
      const flag = eq > 0 && tok.startsWith("--") ? tok.slice(0, eq) : tok;
      let value: string | undefined = eq > 0 && tok.startsWith("--") ? tok.slice(eq + 1) : undefined;
      if (CLI_VALUE_FLAGS.has(flag) && value === undefined) value = w[++i];
      if (value === undefined) continue;
      if (flag === "--transport" || flag === "-t") transport = value.toLowerCase();
      else if (flag === "--scope" || flag === "-s") acc.warnings.add("scope_ignored");
      else if (flag === "-e" || flag === "--env") {
        const eqAt = value.indexOf("=");
        env.push(eqAt < 0 ? { key: value, var: value } : envRef(value.slice(0, eqAt), value.slice(eqAt + 1), acc));
      } else if (flag === "-H" || flag === "--header") {
        const colon = value.indexOf(":");
        if (colon > 0) headers.push(headerRef(value.slice(0, colon).trim(), value.slice(colon + 1), acc));
      } else if (flag === "--url") flagUrl = value;
      else if (flag === "--bearer-token-env-var") headers.push({ name: "Authorization", var: value, scheme: "bearer" });
      continue;
    }
    positional.push(tok);
  }

  const argName = positional[0] !== undefined ? { raw: positional[0], from: "argument" as const } : null;
  if (isJsonForm) {
    if (positional[1] === undefined) return refuse("json_no_server");
    return readDocument(parseJson(positional[1]), "cli", argName, acc);
  }
  // `--` has the command and its arguments after it; without it the second positional is the command.
  const words = rest.length > 0 && positional.length < 2 ? rest : [positional[1], ...rest].filter((x): x is string => x !== undefined);
  const target = flagUrl ?? (/^https?:\/\//i.test(words[0] ?? "") ? words[0] : undefined);
  if (target !== undefined) {
    const explicit = transport === "sse" ? "sse" : transport ? "streamable-http" : null;
    refuseEditorText(target);
    const launch = urlLaunch(target, explicit, acc);
    return finish({ shape: "cli", launch, env, headers, name: argName }, acc);
  }
  if (words.length === 0) return refuse("not_recognised");
  const [command, ...args] = words;
  refuseEditorText(command, ...args);
  return finish({ shape: "cli", launch: { kind: "command", command, args: dockerEnv(command, args, env, acc) }, env, headers, name: argName }, acc);
}

// --- links ------------------------------------------------------------------------------------------

/** Standard or URL-safe base64, as UTF-8. A `+` that a query string turned into a space is put back. */
function fromBase64(text: string): string | null {
  try {
    const clean = text.replace(/ /g, "+").replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "");
    const bin = atob(clean + "=".repeat((4 - (clean.length % 4)) % 4));
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
}

function readLink(body: string, acc: Acc): PasteResult {
  const lower = body.toLowerCase();
  let doc: unknown;
  let name: NameFound | null = null;
  try {
    if (lower.startsWith("vscode:") || lower.startsWith("vscode-insiders:")) {
      doc = parseJson(decodeURIComponent(body.slice(body.indexOf("?") + 1)));
    } else {
      const u = new URL(body);
      const config = u.searchParams.get("config");
      if (config === null) return refuse("link_unreadable");
      const text = config.trim().startsWith("{") ? config : fromBase64(config);
      if (text === null) return refuse("link_unreadable");
      doc = parseJson(text);
      const given = u.searchParams.get("name");
      if (given) name = { raw: given, from: "argument" };
      // `{ "<name>": entry }`, the shape the Cursor page describes, when it holds one server and is no entry.
      if (isObject(doc) && !["command", ...URL_KEYS, "mcpServers", "servers", "context_servers"].some((k) => own(doc as object, k))) {
        const keys = Object.keys(doc);
        if (keys.length === 1) {
          name = name ?? { raw: keys[0], from: "pasted" };
          doc = (doc as Record<string, unknown>)[keys[0]];
        }
      }
    }
  } catch (e) {
    if (e instanceof Refusal && e.code === "json_unreadable") return refuse("link_unreadable");
    if (e instanceof Refusal) throw e;
    return refuse("link_unreadable");
  }
  return readDocument(doc, "link", name, acc);
}

// --- the door ---------------------------------------------------------------------------------------

const LINK = /^(cursor:\/\/|vscode:mcp\/install\?|vscode-insiders:|lmstudio:\/\/add_mcp\?)/i;
const CLI_LINE = /^(claude\s+mcp\s+add(-json)?|codex\s+mcp\s+add|gemini\s+mcp\s+add|code(-insiders)?\s+--add-mcp)(\s|$)/;
const INSTALLER = /^(npx|bunx|pnpm\s+dlx|yarn\s+dlx|bun\s+x)(\s+-[A-Za-z-]+)*\s+add-mcp(\s|@|$)/;
const TOML = /^(\[[A-Za-z_][A-Za-z0-9_.-]*(\.["'][^"']*["'])?\]\s*$|[A-Za-z_][A-Za-z0-9_-]*\s+=\s+\S)/;
const YAML = /^([A-Za-z_][A-Za-z0-9_-]*:(\s|$)|-\s+[A-Za-z_][A-Za-z0-9_-]*:)/;

const encoder = new TextEncoder();

/**
 * Read pasted text. A refusal names a code and nothing it was given. Never throws.
 */
export function parsePaste(text: string): PasteResult {
  // Bytes are never fewer than UTF-16 units, so a long string is refused without being encoded.
  if (text.length > PASTE_LIMIT_BYTES || encoder.encode(text).length > PASTE_LIMIT_BYTES) return fail("too_large");
  const trimmed = text.replace(/\r\n?/g, "\n").trim();
  if (trimmed === "") return fail("empty");
  const body = trimmed.replace(/^[$>]\s+/, "");
  if (body === "$" || body === ">" || body === "") return fail("not_recognised");
  const acc: Acc = { dropped: [], warnings: new Set() };
  try {
    if (LINK.test(body)) return readLink(body, acc);
    const firstLine = body.split("\n", 1)[0];
    if (TOML.test(firstLine)) return refuse("format_toml");
    if (YAML.test(firstLine)) return refuse("format_yaml");
    if (body.startsWith("{")) return readDocument(parseJson(body), "json", null, acc);
    if (body.startsWith("[")) return refuse("json_no_server");
    if (INSTALLER.test(body)) return refuse("installer_command");
    if (CLI_LINE.test(body)) return readCli(body, acc);
    // One rule separates a URL from a command: a first word with a scheme of two or more characters.
    const first = body.split(/\s+/, 1)[0];
    const scheme = /^([A-Za-z][A-Za-z0-9+.-]+):/.exec(first)?.[1]?.toLowerCase();
    if (scheme !== undefined) {
      if (scheme !== "http" && scheme !== "https") return refuse("url_scheme");
      if (body !== first) return refuse("url_unreadable");
      return finish({ shape: "url", launch: urlLaunch(body, null, acc), env: [], headers: [], name: null }, acc);
    }
    return readCommandLine(body, acc);
  } catch (e) {
    return fail(e instanceof Refusal ? e.code : "not_recognised");
  }
}

function fail(code: PasteRefusalCode): PasteResult {
  return { ok: false, refusal: { code } };
}

// --- the other way: a server written as text ---------------------------------------------------------

const BARE_WORD = /^[A-Za-z0-9_@%+=:,./-]+$/;

/** One word of a command line, quoted the way `tokenize` reads it back; `null` when no quoting of this tokenizer's can say it. */
function shellWord(word: string): string | null {
  if (BARE_WORD.test(word)) return word;
  // Single quotes are literal, so any word without a single quote or a newline survives them.
  return word !== "" && !/['\n\r]/.test(word) ? `'${word}'` : null;
}

const canon = (s: NewServer) => JSON.stringify([s.name, s.launch, s.env, s.headers]);

function jsonEntry(s: NewServer): Record<string, unknown> {
  const env = Object.fromEntries(s.env.map((e) => [e.key, `\${${e.var}}`]));
  const headers = Object.fromEntries(s.headers.map((h) => [h.name, `${h.scheme === "bearer" ? "Bearer " : ""}\${${h.var}}`]));
  if (s.launch.kind === "url") {
    return { url: s.launch.url, type: s.launch.transport === "sse" ? "sse" : "http", ...(s.headers.length > 0 && { headers }) };
  }
  return { command: s.launch.command, args: argsOf(s.launch), ...(s.env.length > 0 && { env }) };
}

/**
 * A server as the text a person would paste, so a Registry listing can fill the paste box and the card read it like
 * any other paste. A command line or an address when that reads back as this very server, name included; JSON
 * otherwise, since a line cannot say a variable, a header, or a name the package does not give. References only.
 */
export function serialiseServer(s: NewServer): string {
  if (s.env.length === 0 && s.headers.length === 0) {
    const words = s.launch.kind === "url" ? null : [s.launch.command, ...argsOf(s.launch)].map(shellWord);
    const line = s.launch.kind === "url" ? s.launch.url : words!.every((w) => w !== null) ? words!.join(" ") : null;
    if (line !== null) {
      const back = parsePaste(line);
      if (back.ok && canon(back.reading.server) === canon(s)) return line;
    }
  }
  return JSON.stringify({ mcpServers: { [s.name]: jsonEntry(s) } }, null, 2);
}
