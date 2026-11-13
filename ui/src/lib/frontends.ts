import type { FrontendReport } from "./bindings/FrontendReport";
import type { Kind } from "./bindings/Kind";
import { t } from "./i18n";

/** One line per non-zero count of a frontend import report, in reading order. */
export function reportLines(report: FrontendReport): string[] {
  const lines: string[] = [];
  if (report.matched > 0) lines.push(t("frontends.line.matched", { n: report.matched }));

  const descriptions = report.descriptions ?? 0;
  const covers = report.covers ?? 0;
  if (descriptions > 0 && covers > 0) {
    lines.push(t("frontends.line.fieldsBoth", { d: descriptions, c: covers }));
  } else if (descriptions > 0) {
    lines.push(t("frontends.line.descriptions", { d: descriptions }));
  } else if (covers > 0) {
    lines.push(t("frontends.line.covers", { c: covers }));
  }

  if (report.favorites > 0) lines.push(t("frontends.line.favorites", { n: report.favorites }));
  if (report.collections > 0) lines.push(t("frontends.line.collections", { n: report.collections }));

  if (report.notFound > 0) {
    const roots = [...new Set(report.suggestedRoots ?? [])];
    lines.push(
      roots.length
        ? t("frontends.line.notFoundRoots", { n: report.notFound, roots: roots.join(", ") })
        : t("frontends.line.notFound", { n: report.notFound }),
    );
  }
  return lines;
}

/** Name of a frontend, as the interface shows it. */
export function frontendLabel(kind: Kind): string {
  return t(`frontends.kind.${kind}`);
}
