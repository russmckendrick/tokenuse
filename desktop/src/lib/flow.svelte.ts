import { untrack } from 'svelte';
import { api } from '../api';
import type { DesktopSnapshot, Flow, GraphMetricId as Metric, GraphNodeKind as Kind } from '../types';
export * from './flowData';

// Only the active scope lives in memory. The snapshot poll must not redraw
// the landscape, reset a selection, or reissue a potentially large query.
let key = '';
let generation = -1;
let data = $state.raw<Flow | null>(null);
let failed = $state(false);
let request = 0;
export const view = $state({
  metric: 'spend' as Metric,
  bars: false,
  breakdown: 'project' as Kind,
  bucket: -1,
  replay: false,
  replayDay: null as string | null,
  replayTime: null as number | null,
  replayTop: 0,
  chosen: [] as number[],
  focus: 'project' as Kind,
  left: 'tool' as Kind,
  right: 'model' as Kind,
  row: 'project' as Kind,
  column: 'tool' as Kind,
  initialized: false,
  sessions: false
});

export const flow = {
  get data() {
    return data;
  },
  get failed() {
    return failed;
  },
  async load(s: DesktopSnapshot, retry = false) {
    const scope = JSON.stringify([s.source, s.currency, s.period, s.tool, s.project.identity]);
    if (key === scope && generation === s.data_generation && !retry) return;
    // During a background refresh keep the current chart interactive. The
    // projection's entity indices are local to a response, so restore by ID.
    const previous = scope === key ? untrack(() => data) : null;
    key = scope;
    generation = s.data_generation;
    const seq = ++request;
    failed = false;
    if (!previous) {
      data = null;
      view.bucket = -1;
      view.replayDay = null;
      view.replayTime = null;
      view.replayTop = 0;
      view.chosen = [];
      view.sessions = false;
      view.initialized = false;
    }
    try {
      const result = await api.getFlow();
      if (seq !== request) return;
      if (previous) {
        const chosen = view.chosen.map((i) => {
          const entity = previous.entities[i];
          return result.entities.findIndex((e) => e.kind === entity.kind && e.id === entity.id);
        });
        if (chosen.includes(-1)) view.sessions = false;
        view.chosen = chosen.filter((i) => i >= 0);
        if (view.bucket >= 0) view.bucket = result.buckets.indexOf(previous.buckets[view.bucket]);
      }
      data = result;
    } catch {
      if (seq === request) {
        data = null;
        failed = true;
      }
    }
  }
};
