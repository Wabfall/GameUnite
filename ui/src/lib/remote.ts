/** Remote-play hosts seen on the network and already paired (R2). */
import type { ClientHostView } from "./bindings/ClientHostView";
import type { FoundHostView } from "./bindings/FoundHostView";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";

/** A host found now that is not in the paired list. */
export function unpairedHosts(found: FoundHostView[], paired: ClientHostView[]): FoundHostView[] {
  return found.filter((f) => !paired.some((p) => p.id === f.id));
}

/** "Online" or "Asleep": what the two-second probe said. */
export function hostState(host: ClientHostView): "online" | "asleep" {
  return host.online ? "online" : "asleep";
}

/** `name (address)`, how hosts are listed in Settings. */
export function hostLabel(host: { name: string; addr: string }): string {
  return host.name === host.addr ? host.name : `${host.name} (${host.addr})`;
}

/** True when an item that was running on a host is now among its completed downloads:
 * one library resync follows (R4). */
export function hasFinished(prev: HostDownloadsView[], next: HostDownloadsView[]): boolean {
  for (const before of prev) {
    const after = next.find((h) => h.host === before.host);
    if (!after) continue;
    for (const item of before.downloads.items) {
      if (after.downloads.completed.some((d) => d.key === item.key)) return true;
    }
  }
  return false;
}
