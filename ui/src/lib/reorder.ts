/** `list` with item `i` moved by `delta` (one step); unchanged at the ends. */
export function moveItem<T>(list: T[], i: number, delta: number): T[] {
  const j = i + delta;
  if (i < 0 || i >= list.length || j < 0 || j >= list.length) return list;
  const out = [...list];
  [out[i], out[j]] = [out[j], out[i]];
  return out;
}

/** `library.systemOrder`: the consoles shown, in the order of the editor. */
export function systemOrder(ids: string[], hidden: string[]): string[] {
  return ids.filter((id) => !hidden.includes(id));
}
