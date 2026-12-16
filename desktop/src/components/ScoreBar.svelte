<script lang="ts">
  import { animatedBar } from '../motion';
  import { gradeTone } from '../lib/coachTone';

  export let score = 0;
  export let ariaLabel = '';

  $: clamped = Math.max(0, Math.min(100, Number.isFinite(score) ? score : 0));
  // Inverse of GaugeBar: a HIGH practice score is good. Shares the grade
  // curve with the badge and radial gauge so bar and letter never disagree.
  $: tone = gradeTone(clamped);
</script>

<span class="score-bar" aria-label={`${ariaLabel}: ${Math.round(clamped)}/100`}>
  <span class={`score-fill ${tone}`} use:animatedBar={{ value: clamped }}></span>
</span>

<style>
  .score-bar {
    display: block;
    width: 100%;
    min-width: 0;
    height: 10px;
    background: var(--color-bar-empty);
    mask-image: repeating-linear-gradient(to right, black 0 3px, transparent 3px 5px);
    overflow: hidden;
  }

  .score-fill {
    display: block;
    width: 100%;
    height: 100%;
  }

  .score-fill.good {
    background: var(--color-tertiary);
  }

  .score-fill.warn {
    background: var(--color-warning);
  }

  .score-fill.bad {
    background: var(--color-error);
  }
</style>
