import type { CollectionRow } from "./bindings/CollectionRow";
import { t } from "./i18n";

/** Automatic collections have technical names (`auto:recent`), shown translated. */
export function collectionName(c: Pick<CollectionRow, "kind" | "name">): string {
  return c.kind === "auto" ? t(`collection.${c.name.replace(":", ".")}`) : c.name;
}
