<script lang="ts">
  import {
    Activity,
    ChartNoAxesColumn,
    ChevronDown,
    Folder,
    Grid3X3,
    HeartPulse,
    History,
    Layers,
    Settings,
    TextSearch,
    Waypoints,
    Wrench
  } from '@lucide/svelte';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import type { DesktopSnapshot } from '../types';
  import { groups, type Route, type RouteToolId } from '../lib/router.svelte';

  export let snapshot: DesktopSnapshot;
  export let route: Route;
  export let collapsed: boolean;
  export let navigate: (route: Route) => void;

  const icons = {
    overview: Activity,
    analytics: ChartNoAxesColumn,
    coach: HeartPulse,
    projects: Folder,
    models: Layers,
    tools: Wrench,
    trace: Waypoints,
    matrix: Grid3X3,
    sessions: History,
    scrollback: TextSearch
  };
  let expanded = false;
  $: if (route.page === 'tools') expanded = true;
  $: copy = snapshot.copy;
  $: counts = new Map(snapshot.usage.sections.map((s) => [s.tool, s.usage.calls]));
  $: tools = snapshot.tools
    .filter((t) => t.value !== 'all')
    .sort((a, b) => (counts.get(b.label) ?? 0) - (counts.get(a.label) ?? 0) || a.label.localeCompare(b.label));
</script>

<aside class="sidebar" class:collapsed aria-label={copy.desktop.nav_aria}>
  <nav class="sidebar-nav" aria-label={copy.desktop.nav_aria}>
    {#each Object.entries(groups) as [group, pages]}
      <div class="group" aria-label={copy.desktop[group]}>
        {#if !collapsed}<h2>{copy.desktop[group]}</h2>{/if}
        {#each pages as page}
          {@const active = page === route.page && !route.tool || page === 'sessions' && route.page === 'session'}
          {@const label = copy.desktop[page] ?? copy.nav[page]}
          <div class="nav-row">
            <button class="sidebar-item" class:active aria-current={active ? 'page' : undefined}
              title={label} aria-label={label} onclick={() => navigate({ page })}>
              <svelte:component this={icons[page]} size={16} />
              {#if !collapsed}<span>{label}</span>{/if}
            </button>
            {#if page === 'tools' && !collapsed}
              <button class="disclose" title={copy.desktop.tools_toggle} aria-expanded={expanded}
                onclick={() => expanded = !expanded}><ChevronDown size={14} /></button>
            {/if}
          </div>
          {#if page === 'tools' && expanded}
            {#each tools as tool}
              {@const activeTool = route.page === 'tools' && route.tool === tool.value}
              <button class="sidebar-item tool" class:active={activeTool} title={tool.label}
                aria-label={tool.label} aria-current={activeTool ? 'page' : undefined}
                onclick={() => navigate({ page:'tools', tool:tool.value as RouteToolId })}>
                <ProviderIcon kind="tool" id={tool.value} size={15}/>
                {#if !collapsed}
                  <span>{tool.label}</span><small class="mono">{(counts.get(tool.label) ?? 0).toLocaleString()}</small>
                {/if}
              </button>
            {/each}
          {/if}
        {/each}
      </div>
    {/each}
  </nav>
  <div class="sidebar-foot">
    <button class="sidebar-item" class:active={route.page === 'config'} title={copy.desktop.config}
      aria-label={copy.desktop.config} onclick={() => navigate({page:'config'})}>
      <Settings size={16}/>{#if !collapsed}{copy.desktop.config}{/if}
    </button>
  </div>
</aside>

<style>
  .sidebar {
    background: var(--color-neutral);
    padding: 0 8px 12px;
  }
  .sidebar-nav {
    gap: 20px;
    padding: 21px 0 12px;
  }
  h2 {
    font-size: 10px;
    line-height: 15px;
    text-transform: uppercase;
    letter-spacing: 0.11em;
    color: var(--color-muted-2);
    margin: 0 10px 6px;
    font-weight: 600;
  }
  .nav-row {
    position: relative;
  }
  .sidebar-item {
    color: color-mix(in srgb, var(--color-muted), var(--color-on-surface) 30%);
    margin: 1px 0;
  }
  .sidebar-item:hover,
  .disclose:hover {
    background: var(--color-neutral-hover);
  }
  .sidebar-item.active {
    color: var(--color-primary);
    background: linear-gradient(
      100deg,
      color-mix(in srgb, currentColor 13%, transparent),
      color-mix(in srgb, currentColor 4%, transparent)
    );
  }
  .disclose {
    position: absolute;
    right: 2px;
    top: 4px;
    min-height: 26px;
    padding: 4px;
    background: none;
    border: none;
    color: var(--color-muted);
  }
  .disclose[aria-expanded='false'] :global(svg) {
    transform: rotate(-90deg);
  }
  .tool {
    padding-left: 19px;
    font-size: 12px;
    min-height: 29px;
    gap: 7px;
  }
  small {
    margin-left: auto;
    color: var(--color-muted-2);
    font-size: 10px;
  }
  .collapsed .group + .group {
    border-top: 1px solid var(--color-border-soft);
    padding-top: 9px;
  }
  .collapsed .sidebar-nav {
    gap: 8px;
  }
  @media (max-height: 790px) {
    .sidebar-nav {
      gap: 14px;
      padding-top: 14px;
    }
  }
</style>
