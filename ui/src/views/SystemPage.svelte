<script lang="ts">
  import { api } from "../lib/api";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { SORTS } from "../lib/filters";
  import { t } from "../lib/i18n";
  import { emulatorOptions } from "../lib/launch";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: string } = $props();
  let sys = $state<SystemRow | null>(null);
  let choice = $state<EmulatorChoice | null>(null);

  $effect(() => {
    const want = id;
    void api.systems().then((list) => {
      sys = list.find((s) => s.id === want) ?? null;
      if (sys && sys.artGame !== null) ui.backdrop = { url: mediaUrl(sys.artGame, "art", "backdrop"), soft: true };
    });
    void api
      .systemEmulatorChoice(want)
      .then((c) => (choice = c))
      .catch(() => (choice = null));
  });

  async function pickEmulator() {
    if (!choice) return;
    const system = id;
    await ui.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name: sys?.name ?? system }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setSystemEmulator(system, label || null);
          choice = await api.systemEmulatorChoice(system);
        } catch (e) {
          ui.notify(String(e));
        }
        await ui.closeModal();
      },
    });
  }
</script>

<ListPage base={{ system: id }} sorts={SORTS} defaultSort="name">
  {#snippet head(list, total)}
    <h1>{sys?.name ?? id}</h1>
    <div class="meta">
      {#if sys?.manufacturer}<span>{sys.manufacturer}</span>{/if}
      {#if sys?.year}<span class="dot">{sys.year}</span>{/if}
      <span class="dot">{gamesCount(total)}</span>
    </div>
    <!-- Games of another device run there: no emulator to choose here. -->
    {#if choice && !(list.length && list.every((g) => g.remoteHost !== null))}
      <div class="chips">
        <button class="fx chipb" data-act="emu" tabindex="-1" onclick={pickEmulator}>
          {t("game.emulator", { name: choice.current ?? "?" })}
        </button>
      </div>
    {/if}
  {/snippet}
</ListPage>
