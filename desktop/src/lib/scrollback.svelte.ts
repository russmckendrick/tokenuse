import type { ScrollbackResults, TranscriptBucket } from '../types';

// Keep the last completed request for Back. In-flight work belongs to
// the mounted route, which cancels its debounce and discards late replies.
export const scrollback = $state({
  query: '',
  tool: '',
  project: '',
  submitted: '',
  scope: '',
  top: 0
});
export const archive: {
  generation: string;
  buckets: TranscriptBucket[] | null;
  results: ScrollbackResults | null;
  resultKey: string;
} = { generation: '', buckets: null, results: null, resultKey: '' };
