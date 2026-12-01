import { useEffect, useRef } from "react";
import { thumbGeometry } from "../utils/overlayThumb";

/**
 * The inspector's scrollbar, drawn over the content. Render it as the FIRST
 * child of a `scroll-overlay` scroller: it measures its parent, so there is no
 * ref to pass and no wrapper to add.
 *
 * The host is a zero-height sticky box pinned to the scrollport's top, so it
 * adds no layout and no scrollable overflow; the thumb inside is absolute and
 * moved by `transform`. It sits in the scroller's 6px side padding, which is
 * symmetric and was already there, so content never moves.
 *
 * shortcut: the thumb takes no pointer, so it cannot be dragged and a click
 * on the track does nothing; wheel, trackpad and keyboard scrolling are
 * untouched. Upgrade if a mouse user asks for the drag.
 */
export default function OverlayThumb() {
  const host = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const scroller = host.current?.parentElement;
    const el = thumb.current;
    if (!scroller || !el) return;
    let idle: number | undefined;
    const draw = () => {
      const g = thumbGeometry(scroller);
      el.style.display = g.visible ? "" : "none";
      el.style.height = `${g.height}px`;
      el.style.transform = `translateY(${g.top}px)`;
    };
    const onScroll = () => {
      draw();
      el.dataset.active = "true";
      window.clearTimeout(idle);
      idle = window.setTimeout(() => delete el.dataset.active, 700);
    };
    // Content grows and shrinks (tab switch, a late body): watch the scroller
    // and every direct child, and re-watch when the children change.
    const sizes = new ResizeObserver(draw);
    const watch = () => {
      sizes.disconnect();
      sizes.observe(scroller);
      for (const c of scroller.children) sizes.observe(c);
    };
    const kids = new MutationObserver(() => {
      watch();
      draw();
    });
    watch();
    kids.observe(scroller, { childList: true });
    scroller.addEventListener("scroll", onScroll, { passive: true });
    draw();
    return () => {
      window.clearTimeout(idle);
      sizes.disconnect();
      kids.disconnect();
      scroller.removeEventListener("scroll", onScroll);
    };
  }, []);

  return (
    <div ref={host} aria-hidden="true" className="sticky top-0 h-0 pointer-events-none">
      <div
        ref={thumb}
        style={{ display: "none" }}
        className="absolute -right-[6px] w-[6px] rounded-pill bg-line-2 opacity-0 transition-opacity duration-hover data-[active]:opacity-100 [.scroll-overlay:hover_&]:opacity-100"
      />
    </div>
  );
}
