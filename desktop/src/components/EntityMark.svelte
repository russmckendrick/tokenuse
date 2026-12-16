<script lang="ts">
  import { Folder, Server, Terminal } from '@lucide/svelte';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import type { Entity } from '../types';
  export let entity: Entity;
  export let size = 16;
</script>
{#if entity.kind === 'tool'}
  <ProviderIcon kind="tool" id={entity.id} {size}/>
{:else if entity.kind === 'model'}
  <ProviderIcon id={entity.provider} {size}/>
{:else if entity.kind === 'project'}
  <Folder {size}/>
{:else if entity.kind === 'core_tool'}
  <Terminal {size}/>
{:else}
  <Server {size}/>
{/if}
