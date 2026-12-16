<script lang="ts">
  import { ChevronDown, ChevronUp, X } from '@lucide/svelte';
  import { count } from '../format';
  import type { CopyDeck, SessionDetail } from '../types';

  let {
    call,
    copy,
    index,
    total,
    move,
    close
  }: {
    call: SessionDetail;
    copy: CopyDeck;
    index: number;
    total: number;
    move: (delta: number) => void;
    close: () => void;
  } = $props();

  const d = $derived(copy.desktop);
  const m = $derived(copy.metrics);
  const segments = $derived([
    [m.input, call.input_tokens, 'var(--color-cyan)'],
    [m.output, call.output_tokens, 'var(--color-primary)'],
    [m.cache_read, call.cache_read, 'var(--color-secondary)'],
    [m.cache_write, call.cache_write, 'var(--color-tertiary)']
  ] as const);
  const tokenTotal = $derived(segments.reduce((sum, [, n]) => sum + n, 0));
  const details = $derived([
    [copy.tables.tools, call.tools],
    [copy.session.interaction_mode, call.interaction_mode],
    [d.token_quality_label, call.token_quality],
    [d.time_quality_label, call.timestamp_quality],
    [m.cache_read_price, call.cache_read_rate],
    [m.cache_write_price, call.cache_write_rate],
    [copy.session.reasoning, count(call.reasoning_tokens)],
    [copy.session.web_search, count(call.web_search_requests)]
  ]);
</script>

<aside aria-label={copy.session.call_detail}>
  <header>
    <h3>{copy.session.call_detail}</h3>
    <span class="mono" aria-live="polite" aria-atomic="true">
      {d.call_position.replace('{index}',count(index+1)).replace('{total}',count(total))}
    </span>
    <button title={d.previous_call} aria-label={d.previous_call} disabled={index===0} onclick={()=>move(-1)}><ChevronUp size={16}/></button>
    <button title={d.next_call} aria-label={d.next_call} disabled={index===total-1} onclick={()=>move(1)}><ChevronDown size={16}/></button>
    <button title={copy.actions.close_call_detail} aria-label={copy.actions.close_call_detail} onclick={close}><X size={16}/></button>
  </header>
  {#key call}
    <div class="scroll">
      <div class="headline">
        <div>
          <strong>{call.model}</strong>
          <div class="time mono">{call.timestamp}</div>
        </div>
        <strong class="cost mono" title={call.cost_exact}>{call.cost}</strong>
      </div>
      <section>
        <h4>{copy.tables.prompt}</h4>
        <pre>{call.prompt_full || call.prompt || '—'}</pre>
      </section>
      {#if call.bash_commands.length}
        <section>
          <h4>{copy.session.bash}</h4>
          <pre class="commands">{call.bash_commands.join('\n')}</pre>
        </section>
      {/if}
      <section>
        <h4>{d.token_composition} <span class="mono">{count(tokenTotal)}</span></h4>
        <div class="composition" aria-hidden="true">
          {#each segments as [,n,color]}
            {#if n}<i style:background={color} style:flex-grow={n}></i>{/if}
          {/each}
        </div>
        <dl class="tokens">
          {#each segments as [label,n,color]}
            <div><dt><i style:background={color}></i>{label}</dt><dd>{count(n)}</dd></div>
          {/each}
        </dl>
      </section>
      <dl class="details">
        {#each details as [label,value]}
          <div><dt>{label}</dt><dd>{value}</dd></div>
        {/each}
      </dl>
    </div>
  {/key}
</aside>

<style>
  aside {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
    background: var(--color-neutral);
    border-left: 1px solid var(--color-border);
  }
  header,
  .headline,
  h4,
  dt {
    display: flex;
    align-items: center;
  }
  header {
    height: 43px;
    gap: 3px;
    padding: 0 12px 0 20px;
    border-bottom: 1px solid var(--color-border-soft);
  }
  h3 {
    margin: 0 auto 0 0;
    font-weight: 580;
    font-size: 13px;
  }
  header span,
  .time {
    font-size: 11px;
    color: var(--color-muted);
    margin-right: 6px;
  }
  button {
    min-height: 26px;
    padding: 5px;
    border: 0;
    background: none;
  }
  button:hover:enabled {
    background: var(--color-neutral-hover);
    color: var(--color-primary);
  }
  .scroll {
    padding: 0 20px 20px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .headline {
    justify-content: space-between;
    gap: 10px;
    margin-top: 20px;
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 560;
    font-size: 18px;
    letter-spacing: -0.03em;
  }
  .time {
    margin-top: 5px;
  }
  .cost {
    color: var(--color-primary);
    font-size: 24px;
    letter-spacing: -0.05em;
    white-space: nowrap;
  }
  h4 {
    justify-content: space-between;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.055em;
    font-weight: 570;
    margin: 0 0 10px;
    color: var(--color-muted);
  }
  h4 span {
    color: var(--color-on-surface);
    font-size: 13px;
    letter-spacing: 0;
  }
  section {
    margin-top: 21px;
  }
  pre {
    font: 13px/1.55 var(--font-ui);
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .commands {
    font: 12px/1.55 var(--font-mono);
    padding: 8px 12px;
    background: var(--color-surface);
  }
  .composition {
    display: flex;
    width: 100%;
    height: 6px;
    gap: 2px;
    background: var(--color-border-soft);
  }
  .composition i {
    flex-basis: 0;
    min-width: 2px;
  }
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 13px 18px;
  }
  .tokens {
    margin-top: 14px;
  }
  dt {
    gap: 6px;
    color: var(--color-muted);
    font-size: 11px;
  }
  dt i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
  dd {
    margin: 4px 0 0;
    font: 13px var(--font-mono);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .details {
    margin-top: 19px;
    padding-top: 16px;
    border-top: 1px solid var(--color-border-soft);
    row-gap: 12px;
  }
  .details dd {
    font: 12px/1.4 var(--font-ui);
  }
</style>
