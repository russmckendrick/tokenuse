<script lang="ts">
  import { BellRing, Check, Send } from '@lucide/svelte';
  import icon from '../../tokenusebars.svg';
  import { api } from '../api';
  import type { DesktopSnapshot } from '../types';

  let { snapshot }: { snapshot: DesktopSnapshot } = $props();
  const d = $derived(snapshot.copy.desktop);
  let coach = $state(true);
  let delivery = $state<'ready' | 'pending' | 'queued' | 'failed'>('ready');
  let error = $state('');
  const example = $derived(coach ? snapshot.desktop_settings.coach_example : snapshot.desktop_settings.usage_example);

  async function send() {
    if (delivery === 'pending') return;
    delivery = 'pending';
    try {
      await api.sendTestNotification(coach);
      delivery = 'queued';
    } catch (reason) {
      delivery = 'failed';
      error = reason instanceof Error ? reason.message : String(reason);
    }
  }
</script>

<aside aria-label={d.alert_preview}>
  <h3><BellRing size={16}/>{d.alert_preview}</h3>
  <div class="analysis-switch" role="group" aria-label={d.alert_preview}>
    {#each [true, false] as kind}
      <button aria-pressed={coach === kind} disabled={delivery === 'pending'}
        onclick={() => { coach = kind; delivery = 'ready'; }}>
        {kind ? d.coach_alerts : d.usage_alerts}
      </button>
    {/each}
  </div>
  <div class="desktop" class:usage={!coach}>
    <svg aria-hidden="true" viewBox="0 0 480 150" width="480" height="150" preserveAspectRatio="none">
      {#each Array.from({length: 35}, (_, i) => i) as i}
        <path d={'M-8 '+(25+i*3)+' C130 '+(12+i*4)+' 157 '+(224-i*2)+' 310 '+(78+i*1.7)+' S445 '+(31+i*3)+' 490 '+(5+i*3)}
          fill="none" stroke="var(--sky)" opacity={.58-i*.015}/>
        <path d={'M-8 '+(118+i*1.5)+' C195 '+(158+i*2)+' 212 '+(16+i*2)+' 490 '+(94+i*3)}
          fill="none" stroke="var(--dusk)" opacity={.62-i*.016}/>
      {/each}
    </svg>
    <div class="banner">
      <img src={icon} width="38" height="38" alt=""/>
      <div>
        <strong>{example.title}</strong>
        <p>{example.body}</p>
      </div>
    </div>
  </div>
  <button class="send" disabled={delivery === 'pending'} onclick={send}>
    {#if delivery === 'queued'}<Check size={15}/>{:else}<Send size={15}/>{/if}
    {delivery === 'pending' ? d.test_pending : d.send_test}
  </button>
  <p role="status" class:queued={delivery === 'queued'} class:failed={delivery === 'failed'}>
    {delivery === 'failed' ? d.test_failed.replace('{error}', () => error) : delivery === 'queued' ? d.test_queued : d.test_hint}
  </p>
</aside>

<style>
  aside { min-width:0; display:grid; grid-template-columns:minmax(0,1fr); align-content:start; gap:12px }
  h3 { display:flex; align-items:center; gap:8px; margin:0; font-size:16px; font-weight:570; letter-spacing:-.025em; min-height:42px }
  h3 :global(svg) { color:var(--color-primary) }
  .analysis-switch { width:100% }
  .analysis-switch button { flex:1 }
  .desktop {
    --sky:var(--color-primary); --dusk:var(--color-magenta);
    position:relative; isolation:isolate; overflow:hidden; border-radius:3px;
    padding:26px 5% 82px; min-height:234px;
    background:
      radial-gradient(ellipse at 20% 90%,color-mix(in srgb,var(--dusk) 38%,transparent),transparent 62%),
      radial-gradient(ellipse at 85% 80%,color-mix(in srgb,var(--sky) 37%,transparent),transparent 62%),
      color-mix(in srgb,var(--color-secondary) 14%,var(--color-neutral));
  }
  .usage { --sky:var(--color-cyan); --dusk:var(--color-secondary) }
  .desktop svg { position:absolute; width:100%; bottom:0; left:0; height:64%; z-index:-1 }
  .banner {
    display:flex; gap:12px; align-items:center; padding:16px; margin:auto; max-width:390px;
    background:color-mix(in srgb,var(--color-surface) 92%,transparent); backdrop-filter:blur(16px);
    border-radius:3px; box-shadow:var(--elevation-popover); font-size:13px;
  }
  .banner img { flex:0 0 38px; width:38px; height:38px; border-radius:3px }
  .banner div { min-width:0; overflow-wrap:anywhere }
  p { line-height:1.5; margin:0; font-size:12px; color:var(--color-muted); overflow-wrap:anywhere }
  .banner p { margin-top:4px; color:var(--color-on-surface) }
  .send { min-height:36px; color:var(--color-button-text); background:var(--color-primary); border:none; font-weight:600 }
  .send:hover { background:color-mix(in srgb,var(--color-primary) 89%,var(--color-on-surface)) }
  .send:focus-visible { outline:2px solid var(--color-on-surface); outline-offset:2px }
  .queued { color:var(--color-tertiary) }
  .failed { color:var(--color-error) }
</style>
