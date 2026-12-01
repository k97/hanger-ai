/**
 * Which engine item a switch on screen acts on, and the request it sends.
 *
 * Two surfaces outside an engine's own list find their items here: ⌘K's
 * Switch actions (by name) and the engine tiles on Global's MCP servers rows
 * (by registration key, T2 of docs/plans/2026-11-25-ia-engines-into-global.md).
 * Both send `switchRequestFor`, so a server switched from either is asked for
 * exactly as the inspector's own switch asks for it.
 */

import type { ContextItem, EngineContext } from "../types/engineContext";
import type { SwitchRequest } from "../hooks/useMcpSwitch";
import type { Preview } from "../types/mcpProposals";
import { registrationKey } from "./mcpRegistration";

/** One engine's item for a server, with the context it came from. */
export interface SwitchTarget {
  ctx: EngineContext;
  item: ContextItem;
}

/** The request every switch sends for an item: the state it is not in. */
export function switchRequestFor({ ctx, item }: SwitchTarget): SwitchRequest {
  return {
    engineId: ctx.engine_id,
    engineName: ctx.engine_name,
    key: item.key,
    serverName: item.name,
    file: item.config_path,
    enabled: item.state !== "on",
  };
}

/**
 * The items the switch in a server's inspector header covers
 * (docs/plans/2026-11-25-decisions-round-5.md): every item of exactly that
 * name Hanger can switch, kept ones (`stash:` keys) included, in context
 * order and then item order. An engine that switches by name gives its first:
 * one switch there covers every server of the name, and a second request
 * would find it already as asked.
 */
export function serverSwitchTargets(contexts: readonly EngineContext[], server: string): SwitchTarget[] {
  return contexts.flatMap((ctx) => {
    const items = ctx.items.filter((item) => item.read_only === null && item.name === server);
    return (ctx.switches_by_name ? items.slice(0, 1) : items).map((item) => ({ ctx, item }));
  });
}

/** The header switch's state: every target on, every one off, or some of
 *  each. A yes or a no over the items, never a count. */
export type AllEnginesState = "on" | "off" | "some";

/** `null` when there is nothing to switch, and then no switch is drawn. */
export function allEnginesState(targets: readonly SwitchTarget[]): AllEnginesState | null {
  if (targets.length === 0) return null;
  const on = targets.some((t) => t.item.state === "on");
  const off = targets.some((t) => t.item.state !== "on");
  return on && off ? "some" : on ? "on" : "off";
}

/**
 * What one header click asks for, as `switchRequestFor` asks each item: while
 * any target is on, every one that is on goes off; when all are off, every
 * one comes back on. In the targets' order, which is the order they are sent.
 */
export function allEnginesRequests(targets: readonly SwitchTarget[]): SwitchRequest[] {
  const anyOn = targets.some((t) => t.item.state === "on");
  return (anyOn ? targets.filter((t) => t.item.state === "on") : targets).map(switchRequestFor);
}

/**
 * The engines a header switch-off leaves the server on in: those with an item
 * of that name that is on and that Hanger can switch none of the server's
 * items for. An engine Hanger switches some of is named as switched instead.
 */
export function stillOnEngines(contexts: readonly EngineContext[], server: string): string[] {
  return contexts
    .filter((ctx) => {
      const named = ctx.items.filter((i) => i.name === server);
      return named.some((i) => i.state === "on") && named.every((i) => i.read_only !== null);
    })
    .map((ctx) => ctx.engine_name);
}

/**
 * ⌘K: every item Hanger can switch whose name holds the query, in any case,
 * in context order. Nothing for an empty query.
 */
export function switchableNamed(contexts: readonly EngineContext[], query: string): SwitchTarget[] {
  if (query === "") return [];
  const needle = query.toLowerCase();
  return contexts.flatMap((ctx) =>
    ctx.items
      .filter((item) => item.read_only === null && item.name.toLowerCase().includes(needle))
      .map((item) => ({ ctx, item }))
  );
}

/**
 * "Show it" on a kept server some config file still declares
 * (`KeptOffServer.also_declared`): the inventory's first server with exactly
 * that name. A kept server is declared in no file and has no inventory asset,
 * so any match is a declared one. ⌘K's `switchableNamed` matches substrings
 * among switchable items; this one names a single server, read-only or not.
 */
export function declaredNamed<T extends { name: string }>(tools: readonly T[], name: string): T | null {
  return tools.find((t) => t.name === name) ?? null;
}

/**
 * The item a reach tile switches: in the context of the tile's engine (the one
 * whose `engine_key` is the tile's, exactly), the item whose key is one of the
 * row's registrations. Matched on the key both
 * sides mint from `RegistrationKey`, as the inspector matches its rows
 * (`Flyout.tsx`), never on name or tier: a kept server's `stash:` key is no
 * registration, and an engine's tier word is not the panel's.
 *
 * A grouped row stands for every registration of its name. An engine that
 * switches by name covers them all with one switch, so any of its items will
 * do and one Hanger can switch is preferred. Any other engine holding two of
 * them gets no target: one tile cannot switch two registrations, and the
 * inspector lists each.
 */
export function tileTarget(
  contexts: readonly EngineContext[],
  engineKey: string,
  registrationKeys: readonly string[]
): SwitchTarget | null {
  const ctx = contexts.find((c) => c.engine_key === engineKey);
  if (!ctx) return null;
  const keys = new Set(registrationKeys);
  const matches = ctx.items.filter((i) => keys.has(i.key));
  const [first, second] = matches;
  if (!first) return null;
  if (!second) return { ctx, item: first };
  if (!ctx.switches_by_name) return null;
  return { ctx, item: matches.find((i) => i.read_only === null) ?? first };
}

/** Where a proposal's item opens in the inspector: a registration, a store
 *  skill, or a kept server or skill by its key. `place` is a search hit's:
 *  "global" or the project root. */
export type ProposalPlace =
  | { kind: "tool"; key: string; name: string; path: string; place: string }
  | { kind: "skill"; name: string; path: string; place: string }
  | { kind: "kept"; key: string };

/**
 * The item a waiting proposal would change, as the app's own data knows it,
 * for Review to open (Gate G3). A server: in its engine's context, the kept
 * item of that name when it is coming back on, else the item of that name
 * declared in the file the change lands in, else, in an engine that switches
 * by name, any declared item of that name (Gemini's change lands in its
 * enablement file, not the file that declares the server); then the
 * inventory's registration by that key. A
 * skill going off: the global store's folder of that name, which the skill
 * switch keeps at `<home>/.agents/skills` (`skill_switch::ops`); coming back
 * on, the kept skill of that name. `null` when nothing holds it (not scanned
 * yet, or gone), and the band then opens under the pill instead.
 */
export function proposalPlace(
  p: Preview,
  where: {
    contexts: readonly EngineContext[];
    tools: readonly { id: string; name: string; config_path: string; scope?: { Project?: { root: string } } }[];
    skills: readonly { name: string; path: string; scope?: { Global?: unknown } }[];
    keptSkills: readonly { key: string; name: string }[];
  }
): ProposalPlace | null {
  if (p.target.kind === "server") {
    const { engine_id, config_path } = p.target;
    const ctx = where.contexts.find((c) => c.engine_id === engine_id);
    const named = ctx?.items.filter((i) => i.name === p.name) ?? [];
    const kept = named.find((i) => i.key.startsWith("stash:"));
    const declared = named.filter((i) => !i.key.startsWith("stash:"));
    // A kept server is off already, so only a change to on is about it.
    const item =
      (p.to === "on" ? kept : undefined) ??
      declared.find((i) => i.config_path === config_path) ??
      (ctx?.switches_by_name ? declared[0] : undefined);
    if (!item) return null;
    if (item.key.startsWith("stash:")) return { kind: "kept", key: item.key };
    const tool = where.tools.find((t) => registrationKey(t) === item.key);
    return tool
      ? { kind: "tool", key: item.key, name: tool.name, path: tool.config_path, place: tool.scope?.Project?.root ?? "global" }
      : null;
  }
  // An install has no item in the inventory yet; a skill of the same name is another skill, and the card stays under the pill.
  if (p.target.kind === "profile" || p.target.kind === "skill_install") return null;
  if (p.to === "on") {
    const kept = where.keptSkills.find((s) => s.name === p.name);
    return kept ? { kind: "kept", key: kept.key } : null;
  }
  const skill = where.skills.find((s) => s.scope?.Global && s.path.endsWith(`/.agents/skills/${p.name}`));
  return skill ? { kind: "skill", name: skill.name, path: skill.path, place: "global" } : null;
}
