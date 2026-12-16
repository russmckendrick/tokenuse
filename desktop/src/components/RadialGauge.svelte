<script lang="ts">
  import { gradeTone } from '../lib/coachTone';

  export let score = 0;
  export let label = '';
  export let sublabel = '';
  export let size = 116;
  export let ariaLabel = '';

  $: clamped = Math.max(0, Math.min(100, Number.isFinite(score) ? score : 0));
  $: tone = gradeTone(clamped);
</script>

<span
  class={`radial-gauge ${tone}`}
  role="img"
  aria-label={`${ariaLabel}: ${Math.round(clamped)}/100`}
  style={`width:${size}px;height:${size}px`}
>
  <svg viewBox="0 0 52 52" aria-hidden="true">
    <g transform="translate(4 4)">
    <circle class="dial" cx="22" cy="22" r="23.4" pathLength="100" stroke-dasharray=".42 1.58"/>
    <circle class="inner" cx="22" cy="22" r="16" pathLength="100" stroke-dasharray={`${clamped} 100`}/>
    <circle class="gauge-track" cx="22" cy="22" r="19" pathLength="100"></circle>
    <circle
      class="gauge-progress"
      cx="22"
      cy="22"
      r="19"
      pathLength="100"
      stroke-dasharray={`${clamped} ${100 - clamped}`}
    ></circle>
    {#if clamped}
      <circle class="pin" cx="41" cy="22" r="1.75" transform={`rotate(${clamped*3.6} 22 22)`}/>
    {/if}
    </g>
  </svg>
  <span class="gauge-center">
    <strong class="mono gauge-grade">{label}</strong>
    {#if sublabel}
      <span class="mono gauge-score">{sublabel}</span>
    {/if}
  </span>
</span>

<style>
  .radial-gauge {
    position: relative;
    display: grid;
    place-items: center;
    flex: 0 0 auto;
  }

  svg {
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
  }

  circle {
    fill: none;
    stroke-width: 3;
  }

  .dial {
    stroke: var(--color-muted-2);
    stroke-width: 2.6;
  }
  .inner {
    stroke: currentColor;
    stroke-width: 1.2;
    opacity: 0.48;
  }
  .pin {
    fill: var(--color-on-surface);
    stroke: var(--color-surface);
    stroke-width: 0.9;
  }
  .gauge-track {
    stroke: var(--color-bar-empty);
  }

  .gauge-progress {
    stroke: currentColor;
    stroke-linecap: round;
    transition: stroke-dasharray var(--motion-slow) var(--ease-standard);
  }

  .gauge-center {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 2px;
    text-align: center;
  }

  .gauge-grade {
    font-size: var(--text-display-xl);
    font-weight: 700;
    line-height: 1;
  }

  .radial-gauge.good {
    color: var(--color-tertiary);
  }

  .radial-gauge.warn {
    color: var(--color-warning);
  }

  .radial-gauge.bad {
    color: var(--color-error);
  }

  .gauge-score {
    font-size: var(--text-label);
    color: var(--color-muted);
  }

  @media (prefers-reduced-motion: reduce) {
    .gauge-progress {
      transition: none;
    }
  }
</style>
