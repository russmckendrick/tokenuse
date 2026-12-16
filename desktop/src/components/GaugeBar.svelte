<script lang="ts">
  import { animatedBar } from '../motion';

  export let used = 0;
  export let ariaLabel = '';
  export let usedSuffix = 'used';

  $: clamped = Math.max(0, Math.min(100, Number.isFinite(used) ? used : 0));
  $: tone = clamped >= 88 ? 'hot' : clamped >= 60 ? 'warm' : 'cool';
</script>

<span class="gauge-bar" role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow={clamped} title={Math.round(clamped)+'% '+usedSuffix} aria-label={`${ariaLabel}: ${Math.round(clamped)}% ${usedSuffix}`}>
  <span class={`gauge-fill ${tone}`} use:animatedBar={{ value: clamped }}></span>
</span>

<style>
  .gauge-bar {
    display: block;
    width: 100%;
    min-width: 74px;
    height: 10px;
    position: relative;
    background: var(--color-bar-empty);
    mask-image: repeating-linear-gradient(to right, black 0 3px, transparent 3px 5px);
    overflow: hidden;
  }

  .gauge-bar::after {
    content: '';
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: linear-gradient(
      to right,
      transparent calc(60% - 1px),
      var(--color-surface) calc(60% - 1px) 60%,
      transparent 60% calc(88% - 1px),
      var(--color-surface) calc(88% - 1px) 88%,
      transparent 88%
    );
  }
  .gauge-fill {
    display: block;
    width: 100%;
    height: 100%;
  }

  .gauge-fill.cool {
    background: var(--color-tertiary);
  }

  .gauge-fill.warm {
    background: var(--color-warning);
  }

  .gauge-fill.hot {
    background: var(--color-error);
  }
</style>
