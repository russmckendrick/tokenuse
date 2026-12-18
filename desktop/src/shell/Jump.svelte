<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api } from '../api';
  import { NAV_PAGES, type Route, type RouteToolId } from '../lib/router.svelte';
  import type { DesktopSnapshot, ModelCatalogEntry } from '../types';
  export let snapshot: DesktopSnapshot;
  export let navigate: (route: Route) => void;
  export let openProjectPage: (identity: string, label: string) => void;
  export let openModelPage: (id: string, label: string) => void;
  export let closeModal: () => void;
  export let toggleTheme: () => void;
  export let light: boolean;
  export let openQuickView: () => void;
  export let openModal: (kind: 'shortcuts' | 'report' | 'session') => void;
  let query = '';
  let selected = 0;
  let input: HTMLInputElement;
  let list: HTMLDivElement;
  let models: ModelCatalogEntry[] = [];
  onMount(() => {
    input.focus();
    void api
      .getModelCatalog('all-time')
      .then((data) => (models = data.rows))
      .catch(() => {});
  });
  type Item = { label: string; group: string; alias?: string; run: () => void };
  $: d = snapshot.copy.desktop;
  $: nav = snapshot.copy.nav;
  $: items = [
    ...NAV_PAGES.map((page) => ({
      label: d[page] ?? nav[page],
      group: d.navigation,
      alias: nav[page],
      run: () => navigate({ page })
    })),
    { label: d.open_3d, group: d.flow, alias: nav.graph, run: () => navigate({ page: 'graph' }) },
    ...(['quick', 'shortcuts', 'report', 'session'] as const).map((kind, i) => ({
      label: [d.quick, d.shortcuts, d.export_report, snapshot.copy.actions.open_session_picker][i],
      group: d.navigation,
      run: () => kind === 'quick' ? openQuickView() : openModal(kind)
    })),
    { label: light ? d.dark : d.light, group: d.config, run: toggleTheme },
    ...snapshot.tools
      .filter((t) => t.value !== 'all')
      .map((t) => ({
        label: t.label,
        group: nav.tools,
        run: () => navigate({ page: 'tools', tool: t.value as RouteToolId })
      })),
    ...snapshot.projects
      .filter((p) => p.identity)
      .map((p) => ({ label: p.label, group: nav.projects, run: () => openProjectPage(p.identity!, p.label) })),
    ...models.map((m) => ({
      label: m.name,
      group: nav.models,
      run: () => openModelPage(m.canonical_id, m.name)
    }))
  ] as Item[];
  $: results = items.filter((r) =>
    [r.label, r.alias, r.group].join(' ').toLowerCase().includes(query.trim().toLowerCase())
  );
  function run(item: Item) {
    closeModal();
    item.run();
  }
  async function keyboard(event: KeyboardEvent) {
    if (event.key === 'Enter' && results[selected]) run(results[selected]);
    if (!['ArrowDown', 'ArrowUp'].includes(event.key) || !results.length) return;
    event.preventDefault();
    selected = (selected + results.length + (event.key === 'ArrowDown' ? 1 : -1)) % results.length;
    await tick();
    list.children[selected]?.scrollIntoView({ block: 'nearest' });
  }
</script>
<input bind:this={input} bind:value={query} placeholder={d.jump_hint} oninput={() => selected=0} onkeydown={keyboard} />
<div class="picker-list" bind:this={list}>
  {#each results as item, i}
    <button class:selected={selected === i} onclick={() => run(item)}>{item.label}<small>{item.group}</small></button>
  {:else}
    <p>{snapshot.copy.graph.search_no_results}</p>
  {/each}
</div>
