/** The shortest thumb drawn, in px, so a very long document still leaves
 *  something to see. */
export const MIN_THUMB = 24;

export interface ThumbGeometry {
  visible: boolean;
  /** px */
  height: number;
  /** px from the top of the track */
  top: number;
}

/** Where an overlay scrollbar's thumb sits. The track is the scroller's own
 *  height. Under 2px of overflow draws nothing: layout rounding leaves a
 *  1px "overflow" on panels that do not scroll. */
export function thumbGeometry(m: {
  clientHeight: number;
  scrollHeight: number;
  scrollTop: number;
}): ThumbGeometry {
  const overflow = m.scrollHeight - m.clientHeight;
  if (overflow < 2) return { visible: false, height: 0, top: 0 };
  const height = Math.max(MIN_THUMB, (m.clientHeight * m.clientHeight) / m.scrollHeight);
  const share = Math.min(1, Math.max(0, m.scrollTop / overflow));
  return { visible: true, height, top: share * (m.clientHeight - height) };
}
