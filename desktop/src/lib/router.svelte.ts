import type { ToolId } from '../types';

export type RoutePage =
  | 'overview'
  | 'analytics'
  | 'trace'
  | 'matrix'
  | 'sessions'
  | 'graph'
  | 'coach'
  | 'scrollback'
  | 'tools'
  | 'models'
  | 'projects'
  | 'config'
  | 'session';

export type RouteToolId = Exclude<ToolId, 'all'>;

export type Route = {
  page: RoutePage;
  tool?: RouteToolId;
  sessionKey?: string;
  /** Projects: set for the per-project sub-route, absent on the index. */
  project?: { identity: string; label: string };
  /** Models: set for the per-model sub-route, absent on the index. */
  model?: { id: string; label: string };
};

/** Pages reachable from the sidebar, in nav (and Tab-cycle) order. */
export const groups = {
  usage: ['overview', 'analytics', 'coach'],
  breakdowns: ['projects', 'models', 'tools'],
  flow: ['trace', 'matrix'],
  history: ['sessions', 'scrollback']
} as const;

export const NAV_PAGES: RoutePage[] = [...Object.values(groups).flat(), 'config'];

export function groupFor(page: RoutePage) {
  if (page === 'session') return 'history';
  if (page === 'graph') return 'flow';
  return Object.entries(groups).find(([, pages]) => (pages as readonly string[]).includes(page))?.[0];
}

let route = $state<Route>({ page: 'overview' });

export const router = {
  get route(): Route {
    return route;
  },
  go(next: Route) {
    route = next;
  },
  cycle(delta: number): Route {
    const pages = NAV_PAGES;
    const idx = pages.indexOf(route.page);
    const base = idx === -1 ? 0 : idx;
    const next = pages[(base + delta + pages.length) % pages.length];
    return { page: next };
  }
};
