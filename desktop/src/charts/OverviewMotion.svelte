<script lang="ts">
  import { onMount } from 'svelte';
  import type { createOverviewScene } from './overviewScene';

  let { width, height, light, points, paused, ready = $bindable(false) }: {
    width: number; height: number; light: boolean;
    points: {x:number; y:number}[]; paused: boolean; ready: boolean;
  } = $props();
  let canvas: HTMLCanvasElement;
  let visible = $state(false);
  let inView = $state(false);
  let scene = $state.raw<ReturnType<typeof createOverviewScene>>(null);
  let phase = 0;

  onMount(() => {
    let disposed = false;
    const observer = new IntersectionObserver(entries => inView = entries[0].isIntersecting);
    observer.observe(canvas);
    const visibility = () => visible = !document.hidden;
    visibility();
    document.addEventListener('visibilitychange',visibility);
    const fallback = () => {
      ready = false;
      scene?.dispose();
      scene = null;
    };
    canvas.addEventListener('webglcontextlost',fallback);
    import('./overviewScene').then(({createOverviewScene})=>{
      if (!disposed) scene=createOverviewScene(canvas);
    }).catch(fallback);
    return () => {
      disposed = true;
      observer.disconnect();
      document.removeEventListener('visibilitychange',visibility);
      canvas.removeEventListener('webglcontextlost',fallback);
      fallback();
    };
  });

  $effect(() => {
    if (!scene) return;
    try {
      ready=scene.update(points,width,height,light) && scene.draw(phase);
    } catch {
      ready=false;
    }
  });
  $effect(() => {
    const renderer=scene;
    if (!renderer || !ready || paused || !visible || !inView) return;
    let previous=performance.now();
    let id=requestAnimationFrame(frame);
    function frame(time:number) {
      if (time-previous >= 1000/24) {
        phase+=Math.min(time-previous,100)*.00052;
        previous=time;
        try {
          if (!renderer?.draw(phase)) { ready=false; return; }
        } catch {
          ready=false;
          return;
        }
      }
      id=requestAnimationFrame(frame);
    }
    return () => cancelAnimationFrame(id);
  });
</script>

<canvas bind:this={canvas} class:ready aria-hidden="true"></canvas>
<style>
  canvas { position:absolute; inset:0; width:100%; height:100%; pointer-events:none; opacity:0 }
  .ready { opacity:1 }
</style>
