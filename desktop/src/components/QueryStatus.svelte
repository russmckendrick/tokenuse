<script lang="ts">
  import type { CopyDeck } from '../types';
  export let copy: CopyDeck;
  export let error: string;
  export let retry: () => void;
</script>

{#if error}
  <p role="alert">{error}</p>
  <button onclick={retry}>{copy.desktop.retry}</button>
{:else}
  <div class="query" role="status" aria-busy="true">
    <div class="progress"></div>
    {copy.desktop.loading_label}
  </div>
{/if}

<style>
  .query {
    position: relative;
    padding: 24px 0;
    color: var(--color-muted);
  }
  p {
    color: var(--color-error);
  }
</style>
