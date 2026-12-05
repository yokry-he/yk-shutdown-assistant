export type LoopMode = boolean | [number, number];

export function stepFrame(frame: number, count: number, loop: LoopMode): { frame: number; done: boolean } {
  if (count <= 1) return { frame: 0, done: loop === false };
  if (Array.isArray(loop)) {
    const start = Math.max(0, Math.min(loop[0], count - 1));
    const end = Math.max(start, Math.min(loop[1], count - 1));
    if (frame < start) return { frame: frame + 1, done: false };
    if (frame >= end) return { frame: start, done: false };
    return { frame: frame + 1, done: false };
  }
  const next = frame + 1;
  if (next >= count) {
    return loop ? { frame: 0, done: false } : { frame: count - 1, done: true };
  }
  return { frame: next, done: false };
}
