<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Search } from '@lucide/svelte';
  import { count } from '../format';
  let {
    title,
    length,
    placeholder,
    controls,
    onkeydown,
    query = $bindable()
  }: {
    title: string;
    length: number | undefined;
    placeholder: string;
    controls?: Snippet;
    onkeydown?: (event: KeyboardEvent) => void;
    query: string;
  } = $props();
  let input: HTMLInputElement;
  export function focus() {
    input.focus();
  }
</script>

<header class:expanded={!!controls}>
  <h2>{title} {#if length !== undefined}<span class="mono">{count(length)}</span>{/if}</h2>
  <label>
    <Search size={15}/>
    <input bind:this={input} {onkeydown} type="search" bind:value={query} aria-label={placeholder} {placeholder}/>
  </label>
  {@render controls?.()}
</header>

<style>
  header,
  label {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  header {
    justify-content: space-between;
    height: 48px;
    padding-bottom: 12px;
  }
  .expanded {
    display: grid;
    grid-template-columns: auto minmax(190px, 1fr) minmax(122px, 14%) minmax(136px, 22%);
  }
  .expanded label {
    width: auto;
    margin-left: 12px;
  }
  .expanded input {
    min-width: 0;
  }
  @container (max-width:830px) {
    .expanded {
      grid-template-columns: minmax(180px, 1fr) minmax(120px, 24%) minmax(125px, 31%);
      height: auto;
    }
    .expanded h2 {
      grid-column: 1/-1;
    }
    .expanded label {
      margin-left: 0;
    }
  }
  h2 {
    margin: 0;
    font-weight: 560;
    letter-spacing: -0.035em;
    font-size: 22px;
  }
  h2 span {
    color: var(--color-muted);
    font-size: 15px;
    margin-left: 5px;
  }
  label {
    width: 260px;
    color: var(--color-muted);
    border: 1px solid var(--color-border);
    border-radius: 3px;
    padding: 0 10px;
    background: var(--color-neutral);
  }
  label:focus-within {
    border-color: var(--color-primary);
  }
  input {
    min-height: 30px;
    border: none;
    background: none;
    padding: 5px 0;
  }
  input::placeholder {
    color: var(--color-muted-2);
    opacity: 1;
  }
</style>
