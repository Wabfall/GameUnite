<script lang="ts">
  import { api } from "../lib/api";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { SORTS } from "../lib/filters";
  import { t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: string } = $props();
  let sys = $state<SystemRow | null>(null);
  let choice = $state<EmulatorChoice | null>(null);

  $effect(() => {
    const want = id;
    // The emulator can be changed from the options.
    void ui.settingsVersion;
    void api.systems().then((list) => {
      sys = list.find((s) => s.id === want) ?? null;
      if (sys && sys.artGame !== null) ui.backdrop = { url: mediaUrl(sys.artGame, "art", "backdrop"), soft: true };
    });
    void api
      .systemEmulatorChoice(want)
      .then((c) => (choice = c))
      .catch(() => (choice = null));
  });
</script>

<ListPage base={{ system: id }} sorts={SORTS} defaultSort="name">
  {#snippet head(list, total)}
    <h1>{sys?.name ?? id}</h1>
    <div class="meta">
      {#if sys?.manufacturer}<span>{sys.manufacturer}</span>{/if}
      {#if sys?.year}<span class="dot">{sys.year}</span>{/if}
      <span class="dot">{gamesCount(total)}</span>
    </div>
    <!-- Games of another device run there: no emulator to choose here. An upright phone keeps it in
         the options. -->
    {#if choice && ui.format !== "narrow" && !(list.length && list.every((g) => g.remoteHost !== null))}
      <div class="chips">
        <button
          class="fx chipb"
          data-act="emu"
          tabindex="-1"
          onclick={() => ui.pickSystemEmulator(id, sys?.name ?? id)}
        >
          {t("game.emulator", { name: choice.current ?? "?" })}
        </button>
      </div>
    {/if}
  {/snippet}
</ListPage>
