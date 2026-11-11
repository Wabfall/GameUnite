<script lang="ts">
  import { api } from "../lib/api";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import ListPage from "../components/ListPage.svelte";

  const load = () => api.listGames({ favoritesOnly: true, sort: "ratingDesc", limit: 5000 });
</script>

<ListPage {load} bySystem>
  {#snippet head(all)}
    <h1>{t("page.favorites")}</h1>
    <div class="meta"><span>{gamesCount(all.length)}</span></div>
  {/snippet}
</ListPage>
