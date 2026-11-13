import Rows from "./Rows.svelte";
import type { Layout } from "./types";

/** Home layouts by theme `layout` value; the core only accepts these (`LAYOUTS` in themes.rs). */
const LAYOUTS: Record<string, Layout> = { rows: Rows };

export function layoutFor(id: string | undefined): Layout {
  return LAYOUTS[id ?? "rows"] ?? Rows;
}
