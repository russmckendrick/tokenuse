<script lang="ts">
  import QueryStatus from './QueryStatus.svelte';
  import { api } from '../api';
  import type { DashboardData, DesktopSnapshot } from '../types';
  export let snapshot: DesktopSnapshot;
  let key = '';
  let pending: Promise<DashboardData>;
  $: {
    const scope = JSON.stringify([
      snapshot.source,
      snapshot.data_generation,
      snapshot.period,
      snapshot.project.identity,
      snapshot.tool,
      snapshot.sort,
      snapshot.currency
    ]);
    if (key !== scope) {
      key = scope;
      pending = api.dashboard();
    }
  }
</script>
{#await pending}
  <QueryStatus copy={snapshot.copy} error="" retry={()=>pending=api.dashboard()}/>
{:then dashboard}
  <slot {dashboard}/>
{:catch error}
  <QueryStatus copy={snapshot.copy} error={String(error)} retry={()=>pending=api.dashboard()}/>
{/await}
