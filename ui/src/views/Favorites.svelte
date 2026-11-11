<script lang="ts">
  import { SORTS } from "../lib/filters";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import ListPage from "../components/ListPage.svelte";
</script>

<ListPage base={{ favoritesOnly: true }} sorts={SORTS} defaultSort="name" bySystem>
  {#snippet head(_list, total)}
    <h1>{t("page.favorites")}</h1>
    <div class="meta"><span>{gamesCount(total)}</span></div>
  {/snippet}
</ListPage>
