<script lang="ts">
  import { onMount } from 'svelte';

  const tau = 2 * Math.PI;
  const radius = 76;
  const tilt = 21 / radius;
  const polarScale = Math.sqrt(1 - tilt * tilt);
  const meridians = Array.from({length: 36}, (_, i) => i * tau / 36);
  const latitudes = Array.from({length: 19}, (_, i) => (i - 9) * Math.PI / 20);
  let globe: SVGSVGElement;
  let elapsed = $state(0);
  const spin = $derived(elapsed * tau / 54000);
  const orbit = $derived(Math.PI / 4 + elapsed * tau / 10500);

  onMount(() => {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    let visible = false;
    let frame = 0;
    let last = 0;

    function tick(now: number) {
      if (now - last >= 32) {
        elapsed += now - last;
        last = now;
      }
      frame = requestAnimationFrame(tick);
    }

    function sync() {
      cancelAnimationFrame(frame);
      if (visible && !document.hidden && !reduced.matches) {
        last = performance.now();
        frame = requestAnimationFrame(tick);
      }
    }

    const observer = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      sync();
    });
    observer.observe(globe);
    document.addEventListener('visibilitychange', sync);
    reduced.addEventListener('change', sync);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener('visibilitychange', sync);
      reduced.removeEventListener('change', sync);
    };
  });
</script>

<svg bind:this={globe} aria-hidden="true" viewBox="-110 -92 220 184" fill="none">
  <defs>
    <radialGradient id="earth-light" cx=".3" cy=".23" r=".82">
      <stop stop-color="var(--color-warning)" stop-opacity=".26"/>
      <stop offset=".56" stop-color="var(--color-primary)" stop-opacity=".12"/>
      <stop offset="1" stop-color="var(--color-magenta)" stop-opacity=".025"/>
    </radialGradient>
    <linearGradient id="earth-grid" x1=".25" y1="0" x2=".72" y2="1">
      <stop stop-color="var(--color-warning)"/>
      <stop offset=".5" stop-color="var(--color-primary)"/>
      <stop offset="1" stop-color="var(--color-magenta)" stop-opacity=".35"/>
    </linearGradient>
  </defs>
  <g transform="rotate(21)">
    <circle r="76" fill="url(#earth-light)" stroke="url(#earth-grid)"/>
    <!-- Project each semicircle around the tilted polar axis. -->
    {#each meridians as longitude}
      {@const angle = longitude + spin}
      {@const depth = Math.cos(angle)}
      <path d="M0 -76 A76 76 0 0 1 0 76" stroke="url(#earth-grid)" stroke-width=".8"
        vector-effect="non-scaling-stroke" stroke-opacity={.58 + .38 * depth}
        transform={`matrix(${Math.sin(angle)} ${tilt * depth} 0 ${polarScale} 0 0)`}/>
    {/each}
    {#each latitudes as a}
      <ellipse cy={radius*polarScale*Math.sin(a)} rx={radius*Math.cos(a)} ry={21*Math.cos(a)}
        stroke="url(#earth-grid)" stroke-opacity=".64" stroke-width=".9"/>
    {/each}
  </g>
  <g transform="rotate(-24)" stroke="var(--color-primary)">
    <path d="M-108 0 A108 22 0 1 0 108 0" stroke-width="2"/>
    <path d="M-108 0 A108 22 0 1 1 108 0" stroke-dasharray="2 5" opacity=".48"/>
    {#each Array.from({length: 12}, (_, i) => 11 - i) as step}
      {@const angle = orbit - step * .024}
      {@const x = 108 * Math.cos(angle)}
      {@const y = 22 * Math.sin(angle)}
      {@const visibility = y >= 0 ? 1 : Math.min(1, Math.max(0, (Math.hypot(x, y) - radius) / 8))}
      <g transform={`translate(${x} ${y})`} opacity={visibility * (1 - step / 12)}>
        {#if !step}
          <circle r="9" fill="var(--color-primary)" fill-opacity=".25" stroke="none"/>
          <circle r="4" fill="var(--color-warning)"/>
        {:else}
          <circle r={2.6 - step * .16} fill="var(--color-warning)" stroke="none"/>
        {/if}
      </g>
    {/each}
  </g>
</svg>

<style>
  svg { display:block; width:100%; height:clamp(126px,15cqw,162px) }
</style>
