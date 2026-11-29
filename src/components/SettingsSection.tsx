import type { ReactNode } from "react";
import { sectionHeadClass } from "./typeRoles";

/**
 * One Settings section: its heading over a column of groups. An h3 and not
 * an h2 because the Design system page's own sections hold the level-2
 * headings and the page's test pins exactly those. The gap is spelled here
 * and nowhere imported, so the dev watcher sees an edit to it.
 */
export default function SettingsSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-4">
      <h3 className={sectionHeadClass}>{title}</h3>
      <div className="flex flex-col gap-6">{children}</div>
    </section>
  );
}
