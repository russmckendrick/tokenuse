<script lang="ts">
  import { onMount } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { chartMotion } from './chartMotion.svelte';
  import { drawParticles, type ParticleField } from './landscape';

  let { field, paused = false }: { field: ParticleField; paused?: boolean } = $props();
  const reduced = new MediaQuery('(prefers-reduced-motion: reduce)');
  let canvas: HTMLCanvasElement;
  let visible = $state(false);
  let inView = $state(false);
  let elapsed = 0;

  onMount(() => {
    const observer = new IntersectionObserver(([entry]) => inView = entry.isIntersecting);
    observer.observe(canvas);
    const visibility = () => visible = !document.hidden;
    visibility();
    document.addEventListener('visibilitychange', visibility);
    return () => {
      observer.disconnect();
      document.removeEventListener('visibilitychange', visibility);
    };
  });

  $effect(() => {
    const sky = field;
    const context = canvas.getContext('2d');
    if (!context) return;
    const scale = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.round(sky.width * scale);
    canvas.height = Math.round(sky.height * scale);
    context.scale(scale, scale);
    drawParticles(context, sky, elapsed);
    if (!visible || !inView || paused || chartMotion.paused || reduced.current) return;
    let last = performance.now();
    const tick = (now: number) => {
      if (now - last >= 1000 / 24) {
        elapsed += Math.min(100, now - last) / 1000;
        drawParticles(context, sky, elapsed);
        last = now;
      }
      frame = requestAnimationFrame(tick);
    };
    let frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { position:absolute; inset:0; width:100%; height:100%; pointer-events:none }
</style>
