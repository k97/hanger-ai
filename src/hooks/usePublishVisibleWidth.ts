import { useCallback } from "react";

/** A callback ref that publishes the element's visible width as
 *  `--main-visible` (px) and keeps it current. A callback ref, not an effect on
 *  a ref object: App returns early while onboarding loads, so the column
 *  mounts after the first commit and an empty-deps effect would never see it.
 *  Not a CSS size container: that implies layout containment, which would make
 *  the column the containing block for the fixed-position Tooltip. */
export function usePublishVisibleWidth() {
  return useCallback((el: HTMLElement | null) => {
    if (!el || typeof ResizeObserver === "undefined") return;
    const publish = () => el.style.setProperty("--main-visible", `${el.clientWidth}px`);
    publish();
    const observer = new ResizeObserver(publish);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
}
