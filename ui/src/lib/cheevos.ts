import type { Achievement } from "./bindings/Achievement";
import type { GameProgress } from "./bindings/GameProgress";
import { t } from "./i18n";
import { MEDIA_BASE } from "./media";

export function summary(p: GameProgress): string {
  return t("cheevos.summary", { earned: p.earned, total: p.total, points: p.pointsEarned, max: p.pointsTotal });
}

export function ordered(list: Achievement[]): Achievement[] {
  const earned = list.filter((a) => a.earned).sort((x, y) => (y.earned ?? "").localeCompare(x.earned ?? ""));
  const locked = list.filter((a) => !a.earned).sort((x, y) => x.order - y.order);
  return [...earned, ...locked];
}

export const badgeUrl = (name: string): string => `${MEDIA_BASE}badge/${encodeURIComponent(name)}`;
