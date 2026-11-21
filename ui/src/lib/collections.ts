import type { CollectionRow } from "./bindings/CollectionRow";
import { t } from "./i18n";

/** Automatic collections have technical names (`auto:recent`), shown translated. */
export function collectionName(c: Pick<CollectionRow, "kind" | "name">): string {
  if (c.kind !== "auto") return c.name;
  // Smart ones (`smart:genre:Sports`, `smart:decade:1990`, `smart:top`): made from the metadata.
  const smart = /^smart:([a-z]+)(?::(.*))?$/.exec(c.name);
  if (smart) {
    const [, kind, value] = smart;
    if (kind === "decade" && value) return t("collection.smart.decade", { n: value });
    return value ?? t(`collection.smart.${kind}`);
  }
  return t(`collection.${c.name.replace(":", ".")}`);
}

/** A collection's group as shown: smart groups (`smart:genres`) are translated. */
export function groupLabel(group: string | null): string {
  if (!group) return t("collections.group.default");
  return group.startsWith("smart:") ? t(`collections.group.smart.${group.slice(6)}`) : group;
}
