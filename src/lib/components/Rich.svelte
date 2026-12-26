<script lang="ts">
  // A translated text with **bold** parts and [links].
  import { fill, i18n, type Params } from "../i18n/index.svelte";
  import type { MessageKey } from "../i18n/en";

  let {
    key,
    params,
    onlink,
    disabled = false,
  }: { key: MessageKey; params?: Params; onlink?: () => void; disabled?: boolean } = $props();

  // Split before the values go in: a value is never markup.
  const parts = $derived(
    i18n
      .template(key)
      .split(/(\*\*.+?\*\*|\[.+?\])/)
      .filter((part) => part !== ""),
  );
</script>

{#each parts as part, i (i)}{#if part.startsWith("**")}<strong>{fill(part.slice(2, -2), params)}</strong
    >{:else if part.startsWith("[")}<button class="link" onclick={onlink} {disabled}>{fill(part.slice(1, -1), params)}</button
    >{:else}{fill(part, params)}{/if}{/each}
