<script lang="ts">
  import {
    ChevronLeft,
    ChevronRight,
    Download,
    Moon,
    PanelLeftClose,
    PanelLeftOpen,
    RefreshCw,
    Search,
    Sun
  } from '@lucide/svelte';
  import { groupFor, type Route } from '../lib/router.svelte';
  import type { CopyDeck } from '../types';
  export let copy: CopyDeck;
  export let title: string;
  export let route: Route;
  export let collapsed: boolean;
  export let light: boolean;
  export let canBack: boolean;
  export let canForward: boolean;
  export let back: () => void;
  export let forward: () => void;
  export let toggleSidebar: () => void;
  export let toggleTheme: () => void;
  export let jump: () => void;
  export let refresh: () => void;
  export let openReport: () => void;
  $: d = copy.desktop;
  $: group = groupFor(route.page);
  $: parent = route.project || route.model || route.tool ? copy.nav[route.page] : group ? d[group] : '';
</script>

<header>
  <div class="signature">
    {#if !collapsed}
    <svg class="brand-bars" viewBox="0 0 440 560" aria-hidden="true">
      <defs>
        <linearGradient id="sidebar-bar-gradient" x1="0" y1="0" x2="0" y2="560" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="#ffc06a" />
          <stop offset="45%" stop-color="#ff9a4d" />
          <stop offset="100%" stop-color="#f26a3d" />
        </linearGradient>
      </defs>
      <rect x="0" y="280" width="80" height="280" rx="16" fill="url(#sidebar-bar-gradient)" />
      <rect x="120" y="160" width="80" height="400" rx="16" fill="url(#sidebar-bar-gradient)" />
      <rect x="240" y="0" width="80" height="560" rx="16" fill="url(#sidebar-bar-gradient)" />
      <rect x="360" y="120" width="80" height="440" rx="16" fill="url(#sidebar-bar-gradient)" />
    </svg>
      <strong>{copy.brand.name}</strong>
    {/if}
    <button title={collapsed ? d.expand_sidebar : d.collapse_sidebar} onclick={toggleSidebar}>
      {#if collapsed}<PanelLeftOpen size={16}/>{:else}<PanelLeftClose size={16}/>{/if}
    </button>
  </div>
  <button title={d.back} disabled={!canBack} onclick={back}><ChevronLeft size={18}/></button>
  <button title={d.forward} disabled={!canForward} onclick={forward}><ChevronRight size={18}/></button>
  <div class="crumb">
    {#if parent}<span>{parent}</span><ChevronRight size={13}/>{/if}
    <h1 title={title}>{title}</h1>
  </div>
  <button class="jump" onclick={jump}><Search size={14}/>{d.jump}<kbd>{d.jump_key}</kbd></button>
  <button title={copy.actions.refresh_archive} onclick={refresh}><RefreshCw size={15}/></button>
  <button title={light ? d.dark : d.light} onclick={toggleTheme}>{#if light}<Moon size={17}/>{:else}<Sun size={17}/>{/if}</button>
  <button class="report" onclick={openReport}><Download size={15}/>{d.export_report}</button>
</header>

<style>
  header,
  .signature,
  .crumb {
    display: flex;
    align-items: center;
  }
  header {
    grid-column: 1/-1;
    padding-right: 19px;
    gap: 3px;
    background: var(--color-neutral);
    border-bottom: 1px solid var(--color-border-soft);
  }
  .signature {
    gap: 9px;
    padding: 0 10px 0 19px;
    height: 100%;
    width: var(--rail);
    margin-right: 12px;
    border-right: 1px solid var(--color-border-soft);
    overflow: hidden;
    white-space: nowrap;
    transition: width var(--motion-base);
  }
  .signature:has(button:only-child) {
    justify-content: center;
    padding: 0;
  }
  .signature strong {
    font-size: 15px;
    letter-spacing: -0.03em;
    margin-right: auto;
  }
  .crumb {
    gap: 10px;
    color: var(--color-muted-2);
    margin: 0 auto 0 12px;
    min-width: 0;
  }
  h1 {
    font-size: 13px;
    margin: 0;
    letter-spacing: -0.01em;
    color: var(--color-on-surface);
    text-overflow: ellipsis;
    white-space: nowrap;
    overflow: hidden;
    font-weight: 600;
  }
  button {
    border: 0;
    background: none;
    color: var(--color-muted);
    padding: 6px;
    min-width: 30px;
  }
  button:hover:enabled {
    background: var(--color-neutral-hover);
    color: var(--color-on-surface);
  }
  button:disabled {
    opacity: 0.32;
  }
  button.report,
  .jump {
    border: 1px solid var(--color-border);
    gap: 8px;
    font-size: 12px;
    padding: 6px 11px;
    border-radius: 5px;
  }
  button.report {
    margin-left: 9px;
    color: var(--color-on-surface);
    font-weight: 540;
  }
  .jump {
    margin-right: 10px;
    color: var(--color-muted);
    background: var(--color-surface);
    width: clamp(175px, 17vw, 250px);
    justify-content: flex-start;
  }
  kbd {
    margin-left: auto;
    font: 11px var(--font-ui);
    color: var(--color-muted-2);
  }
</style>
