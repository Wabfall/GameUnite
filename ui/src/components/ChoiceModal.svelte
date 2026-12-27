<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "choice" }> } = $props();
  /** A sentence, not a value: it goes under the action's name, which keeps the whole width. */
  const long = (detail: string | undefined) => (detail?.length ?? 0) > 28;
</script>

<div class="panel" role="dialog" aria-modal="true" aria-label={m.title}>
  <header class="pull">
    {#if m.eyebrow}<div class="eyebrow soft">{m.eyebrow}</div>{/if}
    <h2>{m.title}</h2>
  </header>
  <div class="opts">
    {#each m.options as o (o.id)}
      {#if o.heading}
        <div class="opt-head">{o.label}</div>
      {:else if o.disabled}
        <div class="opt off" class:long={long(o.detail)}>
          <span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}
        </div>
      {:else}
        <button
          class="fx opt"
          class:on={o.on}
          aria-current={o.on ? "true" : undefined}
          class:long={long(o.detail)}
          data-opt={o.id}
          tabindex="-1"
          onclick={() => m.pick(o.id)}
        >
          {#if o.image}<img class="opt-img" src={o.image} alt="" />{/if}{#if o.icon}<i class="opt-ico">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d={o.icon} /></svg>
            </i>{/if}<span>
            {o.label}{#if o.sub}<em>{o.sub}</em>{/if}
          </span>{#if o.detail}<small>
              {o.detail}
            </small>{/if}
        </button>
      {/if}
    {:else}
      <p class="note">{t("set.none")}</p>
      <button class="fx opt" data-opt="close" tabindex="-1" onclick={() => void ui.closeModal()}>
        <span>{t("common.close")}</span>
      </button>
    {/each}
  </div>
  {#if m.note}<p class="opts-note">{m.note}</p>{/if}
</div>
