/** The first key the backend has an annotation for: the asset's own, else, for a
 *  skill selected by its document, the skill's directory (annotations.rs keys a skill
 *  by its directory). `has` is the caller's annotation lookup. */
export function annotatedKey(has: (key: string) => boolean, ...keys: (string | undefined)[]): string | undefined {
  for (const k of keys) {
    if (!k) continue;
    for (const c of [k, k.replace(/\/SKILL\.md$/, "")]) if (has(c)) return c;
  }
  return undefined;
}
