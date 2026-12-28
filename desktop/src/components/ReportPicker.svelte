<script lang="ts">
  import { Check, CodeXml, FileJson, FileText, FolderOpen, Image, PanelsTopLeft, Share2, Sheet, ShieldCheck, Table2, Download } from '@lucide/svelte';
  import type { DesktopSnapshot, PeriodId, ProjectOption, ReportFormatId } from '../types';
  import { api } from '../api';

  export let snapshot: DesktopSnapshot;
  export let projects: ProjectOption[];
  export let period: PeriodId;
  export let project: string;
  export let redacted: boolean;
  export let format: ReportFormatId;
  export let busy: boolean;
  export let selectPeriod: (period: PeriodId) => void;
  export let chooseFolder: () => void;
  export let generate: () => void;

  const icons: Partial<Record<ReportFormatId, typeof Image>> = {html: PanelsTopLeft, pdf: FileText, png: Image, svg: CodeXml, banner: Share2, xlsx: Sheet, csv: Table2, json: FileJson};
  const visual = ['html', 'pdf', 'svg', 'png', 'banner'];
  const isBanner = (value: ReportFormatId) => value.startsWith('banner');
  $: c = snapshot.copy.reports;
  $: banner = isBanner(format);
  // One entry covers every banner size. The sizes sit under the preview.
  $: sizes = snapshot.report_formats.filter(o => isBanner(o.value));
  $: choices = snapshot.report_formats.filter(o => !isBanner(o.value) || o === sizes[0]);
  $: detail = !banner && !visual.includes(format);
  $: description = banner ? c.banner_detail : detail ? c.data_detail : format === 'html' || format === 'pdf' ? c.deck_detail : c.image_detail;
  $: privacy = banner ? c.hint_banner : redacted ? c.hint_redacted : detail ? c.hint_data : c.hint_visual;
  // Every other format shares one preview, so switching between them is free.
  $: previewed = banner ? format : 'svg' as ReportFormatId;
  $: preview = projects.length ? api.reportPreview(previewed, period, project || null, redacted) : null;
</script>

<div class="picker">
  <div class="scope">
    <div class="period" role="group" aria-label={c.period}>
      {#each snapshot.periods as option}
        <button type="button" aria-pressed={period === option.value} onclick={() => selectPeriod(option.value)}>{option.label}</button>
      {/each}
    </div>
    <select bind:value={project} aria-label={c.project} disabled={!projects.length}>
      {#each projects as option}
        <option value={option.identity ?? ''}>{option.label}</option>
      {/each}
    </select>
  </div>
  <div class="studio">
    <div class="formats">
      {#each [true, false] as isVisual}
        <div role="group" aria-label={isVisual ? c.visual : c.data}>
          <small>{isVisual ? c.visual : c.data}</small>
          {#each choices.filter(o => visual.includes(o.value) === isVisual) as option}
            {@const pressed = isBanner(option.value) ? banner : format === option.value}
            <button type="button" aria-pressed={pressed} onclick={() => { if (!pressed) format = option.value; }}>
              <svelte:component this={icons[option.value]} size={16} />
              {isBanner(option.value) ? c.banner_title : option.label}
              {#if pressed}<Check size={16}/>{/if}
            </button>
          {/each}
        </div>
      {/each}
    </div>
    <div class="proof">
      <div class="scene" class:mount={banner}>
        {#if preview}
          {#await preview}
            <span>{snapshot.copy.desktop.loading_label}</span>
          {:then svg}
            <img alt={banner ? c.banner_title : c.overview} src={'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg)} width="1600" height="900" />
          {:catch failure}
            <span role="alert">{String(failure)}</span>
          {/await}
        {/if}
      </div>
      {#if banner}
        <div class="sizes" role="group" aria-label={c.banner_size}>
          {#each sizes as option}
            <button type="button" aria-pressed={format === option.value} onclick={() => format = option.value}>{option.label}</button>
          {/each}
        </div>
      {:else}
        <div class="caption"><b>{c.overview} · {c.scope}</b><span>{snapshot.currency}</span></div>
      {/if}
      <p aria-live="polite">{description}</p>
    </div>
  </div>
  <div class="privacy" class:warn={!redacted && detail && snapshot.source === 'live'}>
    <label><input type="checkbox" bind:checked={redacted} disabled={banner}/><ShieldCheck size={16}/>{c.redaction}</label>
    <p aria-live="polite">{snapshot.source === 'sample' ? c.sample_no_raw_archive : privacy}</p>
  </div>
  <div class="destination">
    <button type="button" title={snapshot.report_dir} onclick={chooseFolder}><FolderOpen size={16}/>{snapshot.copy.actions.folder}</button>
    <span title={snapshot.report_dir}>{snapshot.report_dir}</span>
    <button class="save" type="button" disabled={!projects.length || busy} onclick={generate}>
      <Download size={16}/>{c.download} {banner ? 'PNG' : format.toUpperCase()}
    </button>
  </div>
</div>

<style>
  .picker { color:var(--color-on-surface); display:grid; gap:14px; min-width:0; grid-template-columns:minmax(0,1fr); }
  .scope,.destination,.privacy,.caption,.period,label {display:flex; align-items:center; gap:10px; min-width:0}
  .scope select {flex:1; min-width:0}
  .period {gap:2px; background:var(--color-surface); padding:3px}
  button {white-space:nowrap}
  .period button,.sizes button,.formats button {border:0; background:transparent; color:var(--color-muted)}
  .period button:hover,.sizes button:hover,.formats button:hover {background:var(--color-neutral-hover); color:var(--color-on-surface)}
  button[aria-pressed=true] {background:color-mix(in srgb,var(--color-primary) 15%,var(--color-surface)); color:var(--color-primary); font-weight:600}
  button[aria-pressed=true]:hover {background:color-mix(in srgb,var(--color-primary) 21%,var(--color-surface))}
  .studio {display:grid; grid-template-columns:190px minmax(0,1fr); gap:20px}
  .formats {display:grid; gap:12px; align-content:start}
  small {display:block; color:var(--color-muted); font-size:11px; font-weight:600; letter-spacing:.08em; text-transform:uppercase; padding:4px 8px}
  .formats button {justify-content:start; width:100%; height:39px; gap:10px}
  .formats button :global(svg:nth-child(2)) {margin-left:auto}
  .scene {display:grid; place-items:center; position:relative; aspect-ratio:16/9; background:var(--color-surface); overflow:auto}
  /* Banners are graphite too. Show where the frame ends. */
  .scene.mount {background:var(--color-neutral-hover)}
  .scene img {display:block; position:absolute; inset:0; width:100%; height:100%; object-fit:contain}
  .scene span {position:absolute; inset:10%; overflow:auto; overflow-wrap:anywhere; color:var(--color-muted)}
  .caption {justify-content:space-between; margin:12px 0 4px}
  .sizes {display:flex; flex-wrap:wrap; gap:2px; padding:3px; margin:8px 0 4px; background:var(--color-surface)}
  .sizes button {flex:1}
  .caption span,.destination span {font:12px var(--font-mono); color:var(--color-muted)}
  p {margin:0; color:var(--color-muted); font-size:12px; overflow-wrap:anywhere}
  .privacy {padding:12px; background:var(--color-surface); gap:22px}
  .privacy label {font-weight:600; flex:none; cursor:pointer}
  .privacy input {width:16px; height:16px; margin:0; accent-color:var(--color-primary)}
  .privacy input:disabled {opacity:.45}
  .privacy input:focus-visible,select:focus-visible {outline:2px solid var(--color-primary)}
  .warn p {color:var(--color-warning)}
  .destination span {white-space:nowrap; overflow:hidden; text-overflow:ellipsis; flex:1}
  .save {background:var(--color-primary); color:var(--color-button-text); font-weight:700; padding:10px 20px; border-color:transparent}
  .save:hover {filter:brightness(1.1)}
  .save:focus-visible {outline-color:var(--color-button-text); outline-offset:-4px}
  @media(max-width:740px) {
    .scope {flex-direction:column; align-items:stretch}
    .period {flex-wrap:wrap}
    .period button {flex:1}
    .studio {grid-template-columns:160px minmax(0,1fr); gap:10px}
    .formats button {height:34px}
  }
  @media(max-width:550px) {
    .studio {grid-template-columns:minmax(0,1fr)}
    .formats {grid-template-columns:1fr 1fr}
    .privacy {flex-wrap:wrap;gap:8px}
  }
</style>
