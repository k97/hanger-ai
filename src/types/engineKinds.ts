/**
 * One engine's tabs, from `get_engine_kinds`. Every figure is counted by the
 * backend; draw them, do not sum or filter them.
 */
export interface EngineKind {
  /** The `assets.category` value: the tab ids Skills, Tools, Rules, Subagents map to these. */
  category: "skill" | "tool" | "rule" | "subagent";
  /** The engine's own word for the kind; `null` where Hanger's name stands. */
  label: string | null;
  /** Global assets of this kind the engine reaches (MCP servers: distinct names it registers). */
  count: number;
}

export interface EngineKinds {
  /** A `HOSTS` id, the picked-engine lens's `engine_id`. */
  engine_id: string;
  /** In tab order: skill, tool, rule, subagent. */
  kinds: EngineKind[];
  /** The All tab's figure: the sum of `kinds`, computed by the backend. */
  all: number;
}
