<script lang="ts">
  /**
   * The whole screen while a game starts or runs, here or on a host: GameUnite shows either
   * the game or its menus, never one over the other.
   */
  import { glyph } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  const order = ["connecting", "waking", "starting", "streaming"];
  const game = $derived(ui.playing);
  const current = $derived(order.indexOf(game?.step ?? ""));
  /** Id of a game without any picture. */
  let missing = $state<number | null>(null);
  /** Only a cover: shown whole instead of a slice of it. */
  let tall = $state(false);

  function progress(step: string): "done" | "now" | "wait" {
    const at = order.indexOf(step);
    if (at < current) return "done";
    return at === current ? "now" : "wait";
  }
</script>

{#if game}
  <div class="game-screen" role="dialog" aria-label={game.name}>
    {#if missing !== game.id}
      <img class="back" src={mediaUrl(game.id, "art", "wide")} alt="" />
    {/if}
    <div class="shade"></div>
    {#if missing !== game.id}
      <div class="art">
        <img
          src={mediaUrl(game.id, "art", "wide")}
          alt=""
          class:tall
          onload={(e) => {
            const img = e.currentTarget as HTMLImageElement;
            tall = img.naturalHeight > img.naturalWidth;
          }}
          onerror={() => (missing = game.id)}
        />
      </div>
    {/if}
    <div class="body">
      {#if game.host}
        <p class="eyebrow">{t("remote.launch.eyebrow", { host: game.host })}</p>
      {:else if game.emulator}
        <p class="eyebrow">{game.emulator}</p>
      {/if}
      <h2>{game.name}</h2>
      {#if game.step === "playing"}
        <p class="now-playing">{t("playing.now")}</p>
      {:else}
        <ol>
          <li class={progress("connecting")}>
            <span class="mark"></span>{t("remote.launch.connecting", { host: game.host ?? "" })}
          </li>
          {#if current >= order.indexOf("waking") && ui.woken}
            <li class={progress("waking")}>
              <span class="mark"></span>{t("remote.launch.waking", { host: game.host ?? "" })}
            </li>
          {/if}
          <li class={progress("starting")}>
            <span class="mark"></span>{t("remote.launch.starting", { name: game.name })}
          </li>
          <li class={progress("streaming")}>
            <span class="mark"></span>{t("remote.launch.streaming")}
          </li>
        </ol>
      {/if}
      <button class="btn f" tabindex="-1" onclick={() => void ui.leaveGame()}>
        {t(
          game.step !== "playing"
            ? "common.cancel"
            : ui.capabilities?.canKillGame === false
              ? "hint.back"
              : "playing.close",
        )}
      </button>
    </div>
    {#if game.step !== "playing" && !ui.touchOnly}
      <p class="keys"><b>{glyph(ui.glyphs, "back")}</b>{t("common.cancel")}</p>
    {/if}
  </div>
{/if}

<style>
  /* Over the menus and their hints, under the messages and the dialogs. */
  .game-screen {
    position: fixed;
    inset: 0;
    z-index: 15;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    align-content: center;
    justify-content: center;
    gap: 2rem 3rem;
    overflow: hidden;
    padding: 2rem;
    background: #07090d;
  }
  .back,
  .shade {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .back {
    max-width: none;
    object-fit: cover;
    filter: blur(40px) saturate(1.2);
    transform: scale(1.15);
  }
  .shade {
    background: rgba(6, 8, 12, 0.72);
  }
  .art {
    position: relative;
    width: min(46vw, 42rem);
    min-width: min(18rem, 100%);
    aspect-ratio: 16 / 9;
    border-radius: 0.9rem;
    overflow: hidden;
    background: #111;
    box-shadow: 0 1.5rem 4rem rgba(0, 0, 0, 0.6);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .art img.tall {
    object-fit: contain;
  }
  .body {
    position: relative;
    max-width: 26rem;
  }
  .eyebrow {
    text-transform: uppercase;
    letter-spacing: 0.12em;
    font-size: 0.78rem;
    opacity: 0.7;
    margin: 0 0 0.4rem;
  }
  h2 {
    margin: 0 0 1.4rem;
    font-size: 2rem;
  }
  .now-playing {
    margin: 0 0 1.6rem;
    font-size: 1.05rem;
    opacity: 0.8;
  }
  ol {
    list-style: none;
    margin: 0 0 1.6rem;
    padding: 0;
    display: grid;
    gap: 0.7rem;
    font-size: 1.05rem;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    opacity: 0.45;
  }
  li.now,
  li.done {
    opacity: 1;
  }
  .mark {
    width: 1rem;
    height: 1rem;
    border-radius: 999px;
    border: 2px solid currentColor;
    flex: none;
  }
  li.done .mark {
    border: 0;
    background: #34c759
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath fill='none' stroke='%230b0c10' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round' d='M5 12.5l4.5 4.5L19 7.5'/%3E%3C/svg%3E")
      center / 72% no-repeat;
  }
  li.now .mark {
    border-right-color: transparent;
    animation: spin 0.8s linear infinite;
  }
  .keys {
    position: absolute;
    right: max(1.5rem, env(safe-area-inset-right, 0px));
    bottom: calc(1rem + env(safe-area-inset-bottom, 0px));
    margin: 0;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.95rem;
    opacity: 0.86;
  }
  .keys b {
    display: grid;
    place-items: center;
    min-width: 1.5rem;
    height: 1.5rem;
    box-sizing: border-box;
    padding: 0 0.4rem;
    border-radius: 0.75rem;
    background: rgba(255, 255, 255, 0.18);
    font-size: 0.8rem;
  }
  /* A phone held sideways: the picture beside the steps, and Cancel always on screen. */
  @media (max-height: 520px) and (min-width: 560px) {
    .game-screen {
      flex-wrap: nowrap;
      gap: 2rem;
      padding: 1rem max(1.5rem, env(safe-area-inset-left, 0px));
    }
    .art {
      flex: none;
      width: 200px;
      min-width: 0;
      aspect-ratio: 3 / 4;
    }
    .art:has(img:not(.tall)) {
      width: min(300px, 34vw);
      aspect-ratio: 16 / 9;
    }
    .body {
      min-width: 0;
    }
    h2 {
      margin-bottom: 0.8rem;
      font-size: 1.6rem;
    }
    ol {
      gap: 0.5rem;
      margin-bottom: 1rem;
      font-size: 1rem;
    }
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
