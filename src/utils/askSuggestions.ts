/**
 * The Ask bar's suggested questions: fixed strings chosen by screen and selection (plan R11),
 * most useful first, at most five. A chip's text is what is sent when it is clicked, and a name
 * is only ever interpolated into text. Every question is one the Agent's tools can answer
 * (`mcp_server/strings.rs`); the strings live in `agentCopy.ts`.
 */
import {
  ASK_Q_ASSET_INTACT,
  ASK_Q_ASSET_REMOVE,
  ASK_Q_BROKEN,
  ASK_Q_BROKEN_MACHINE,
  ASK_Q_COSTLIEST_SERVERS,
  ASK_Q_FIND_SKILL,
  ASK_Q_FIX_FIRST,
  ASK_Q_SERVERS_OFF,
  ASK_Q_SERVERS_SHARED,
  ASK_Q_SERVER_COST,
  ASK_Q_SERVER_ENGINES,
  ASK_Q_SERVER_TOOLS,
  ASK_Q_UNPARSED,
  askQAssetReadBy,
  askQEngineBroken,
  askQEngineServers,
  askQRepoUnparsed,
} from "./agentCopy";

export type AskContext = {
  screen: "global" | "review" | "repo";
  repoName?: string;
  selection:
    | { kind: "none" }
    | { kind: "asset"; asset: "skill" | "rule" | "subagent" | "server"; name: string; annotated: boolean }
    | { kind: "engine"; name: string };
};

export type Suggestion = { id: string; text: string };

const MAX_SUGGESTIONS = 5;
const hasText = (s: string | undefined): s is string => s !== undefined && s.trim() !== "";

// Functions, so every call hands out fresh objects and a caller cannot change the module's lists.
const wholeSetup = (): Suggestion[] => [
  { id: "broken", text: ASK_Q_BROKEN },
  { id: "costliest-servers", text: ASK_Q_COSTLIEST_SERVERS },
  { id: "servers-off", text: ASK_Q_SERVERS_OFF },
  { id: "servers-shared", text: ASK_Q_SERVERS_SHARED },
  { id: "find-skill", text: ASK_Q_FIND_SKILL },
];
const needsReview = (): Suggestion[] => [
  { id: "broken", text: ASK_Q_BROKEN },
  { id: "fix-first", text: ASK_Q_FIX_FIRST },
  { id: "unparsed", text: ASK_Q_UNPARSED },
];

function suggestionsFor({ screen, repoName, selection }: AskContext): Suggestion[] {
  // An asset the run would refuse (not annotated) falls through to the screen's chips.
  if (selection.kind === "asset" && selection.annotated) {
    if (selection.asset === "server") {
      return [
        { id: "server-engines", text: ASK_Q_SERVER_ENGINES },
        { id: "server-tools", text: ASK_Q_SERVER_TOOLS },
        { id: "server-cost", text: ASK_Q_SERVER_COST },
      ];
    }
    return [
      { id: "asset-read-by", text: askQAssetReadBy(selection.asset) },
      { id: "asset-intact", text: ASK_Q_ASSET_INTACT },
      { id: "asset-remove", text: ASK_Q_ASSET_REMOVE },
    ];
  }
  if (screen === "global" && selection.kind === "engine" && hasText(selection.name)) {
    return [
      { id: "engine-servers", text: askQEngineServers(selection.name) },
      { id: "engine-broken", text: askQEngineBroken(selection.name) },
    ];
  }
  // A repository's run is about the whole machine, so the second chip says so rather than naming the repo.
  if (screen === "repo" && hasText(repoName)) {
    return [
      { id: "repo-unparsed", text: askQRepoUnparsed(repoName) },
      { id: "repo-broken", text: ASK_Q_BROKEN_MACHINE },
    ];
  }
  return screen === "review" ? needsReview() : wholeSetup();
}

/** The lists are static and unique by construction; the test pins both. */
export const capSuggestions = (list: Suggestion[]): Suggestion[] => list.slice(0, MAX_SUGGESTIONS);
export const askSuggestions = (ctx: AskContext): Suggestion[] => capSuggestions(suggestionsFor(ctx));

/** Every question that fits the screen, for the "All suggestions" menu: the context's own, then the screen's
 *  whole-setup questions, each once and none cut. */
export function askAllSuggestions(ctx: AskContext): Suggestion[] {
  const seen = new Set<string>();
  return [...suggestionsFor(ctx), ...(ctx.screen === "review" ? needsReview() : wholeSetup())].filter((s) => !seen.has(s.id) && seen.add(s.id));
}
