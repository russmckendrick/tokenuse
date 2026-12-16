<script lang="ts">
  import { landscape, type Ramp } from './landscape';

  let {
    values,
    maximum = 0,
    ramp = 'pulse',
    bars = false
  }: {
    values: number[];
    maximum?: number;
    ramp?: Ramp;
    bars?: boolean;
  } = $props();
  let canvas: HTMLCanvasElement;
  let width = $state(0),
    height = $state(0);

  // Pointer and keyboard focus live in the HTML overlay. Only redraw the
  // terrain when the series, its size, or the document palette changes.
  $effect(() => {
    if (!width || !height) return;
    const series = $state.snapshot(values);
    const w = width,
      h = height,
      columns = bars,
      options = { ramp, maximum };
    const root = document.documentElement;
    let frame = 0;
    function schedule() {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        landscape(canvas, series, w, h, root.dataset.theme === 'light', columns, options);
      });
    }
    const observer = new MutationObserver(schedule);
    observer.observe(root, { attributes: true, attributeFilter: ['data-theme'] });
    schedule();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });
</script>

<canvas aria-hidden="true" bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height}></canvas>
<style>
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
