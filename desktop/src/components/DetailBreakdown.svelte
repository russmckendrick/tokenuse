<script lang="ts" module>
  import type { Ranking } from '../lib/rankData';

  type Page = 'project' | 'model' | 'tool';
  const modes: Record<Page, Ranking[]> = {
    project: ['by_activity', 'tools', 'commands', 'mcp_servers'],
    model: ['by_activity', 'projects'],
    tool: ['projects', 'models', 'sessions']
  };
  const selected = $state<Record<Page, number>>({ project: 0, model: 0, tool: 0 });
</script>

<script lang="ts">
  import type { CopyDeck, DashboardData, ToolPageData } from '../types';
  import RankExplorer from './RankExplorer.svelte';

  let { page, scope, dashboard, copy, openProject, openModel, openSession }: {
    page: Page;
    scope: string;
    dashboard: DashboardData | ToolPageData['dashboard'];
    copy: CopyDeck;
    openProject?: (name: string) => void;
    openModel?: (id: string, name: string) => void;
    openSession?: (key: string) => void;
  } = $props();

  const mode = $derived(modes[page][selected[page]]);
  const labels = $derived({
    by_activity: copy.categories.heading,
    tools: copy.panels.core_tools,
    commands: copy.panels.shell_commands,
    mcp_servers: copy.panels.mcp_servers,
    projects: copy.desktop.top_projects,
    project_tools: copy.panels.project_spend_by_tool,
    models: copy.desktop.top_models,
    sessions: copy.panels.top_sessions
  });
</script>

<section>
  <div class="analysis-head">
    <h2>{copy.desktop.activity}</h2>
    <div class="analysis-switch" role="group" aria-label={copy.desktop.activity}>
      {#each modes[page] as id,i}
        <button aria-pressed={id===mode} onclick={()=>selected[page]=i}>{labels[id]}</button>
      {/each}
    </div>
  </div>
  {#key [scope,mode].join(':')}
    <RankExplorer {mode} {scope} {page} {copy} {dashboard} {openProject} {openModel} {openSession}/>
  {/key}
</section>

<style>
  section { min-width:0; margin-block:10px }
</style>
