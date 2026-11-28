import type { PaletteAction, SearchHit } from "../components/SearchPalette";
import { ASK_ABOUT_MACHINE, OPENS_AGENT_TAB, askAboutLine } from "./agentCopy";
import { goToFinds } from "./switchCopy";

const GROUP = "Actions";

/** "Ask about {name}" for the palette's top hit: the asset, or an MCP tool's server. */
export function askAboutAction(hit: SearchHit, onRun: (hit: SearchHit) => void): PaletteAction {
  return {
    id: `ask:${hit.kind}:${hit.id}`,
    label: askAboutLine(hit.server ?? hit.name),
    detail: OPENS_AGENT_TAB,
    group: GROUP,
    onRun: () => onRun(hit),
  };
}

/** "Ask about my machine", found by the Go to rule; it reads no scan. */
export function askAboutMachineAction(query: string, onRun: () => void): PaletteAction[] {
  return goToFinds(query, ASK_ABOUT_MACHINE) ? [{ id: "ask:machine", label: ASK_ABOUT_MACHINE, group: GROUP, onRun }] : [];
}
