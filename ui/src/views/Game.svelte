<script lang="ts">
  let { id, active }: { id: number; active: boolean } = $props();
</script>

<div class="scroller"><div class="inner"><h1>{id} {active}</h1></div></div>
