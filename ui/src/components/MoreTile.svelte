<script lang="ts">
  let { label, onclick }: { label: string; onclick: () => void } = $props();
</script>

<button class="fx tile poster more" tabindex="-1" {onclick}><span><b>›</b>{label}</span></button>
