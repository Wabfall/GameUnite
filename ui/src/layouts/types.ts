import type { Component, Snippet } from "svelte";
import type { CollectionRow } from "../lib/bindings/CollectionRow";
import type { GameSummary } from "../lib/bindings/GameSummary";
import type { HomeRow } from "../lib/bindings/HomeRow";
import type { SystemRow } from "../lib/bindings/SystemRow";

export type Hero =
  { kind: "game"; g: GameSummary } | { kind: "system"; s: SystemRow } | { kind: "collection"; c: CollectionRow };

/** What Home gives a layout: the data and the focus state it keeps itself. */
export type LayoutProps = {
  rows: HomeRow[];
  hero: Hero | null;
  rowIndex: number;
  offset: number;
  /** Used with the fingers: the rows scroll freely, none is lit. */
  free: boolean;
  track?: HTMLElement;
  rowTitle: (r: HomeRow) => string;
  continueSub: (g: GameSummary) => string;
  /** Said at the top of a layout that scrolls; elsewhere Home shows it over the page. */
  notice?: Snippet;
};

export type Layout = Component<LayoutProps, Record<string, never>, "track">;
