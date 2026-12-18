import { test } from 'node:test';
import assert from 'node:assert/strict';
import { forecast, nearest, parallelMinutes, sessionLanes } from '../src/lib/insights.ts';

test('Runway uses complete days including quiet days and changes only future spend', () => {
  const data = {
    today:'2028-02-02',
    daily:[7,13],
    history:[...Array(21).fill(4),0,0,7,0,0,0,7]
  };
  const base = forecast(data,7,1,47);
  assert.equal(base.length,29);
  assert.equal(base.pace,2);
  assert.equal(base.end,74);
  assert.equal(base.allowance,1);
  assert.equal(base.crossing,16);
  const adjusted = forecast(data,7,.5,47);
  assert.equal(adjusted.end,47);
  assert.equal(adjusted.crossing,-1);
  assert.deepEqual(adjusted.points.slice(0,3),[0,7,20]);
  assert.equal(forecast(data,28,1,47).pace,3.5);
});

test('Runway handles an exceeded target, missing baseline and the final day', () => {
  const data = {today:'2026-04-01',daily:[25],history:Array(28).fill(0)};
  const sparse = forecast(data,7,1,10);
  assert.equal(forecast({...data,history:[]},7,1,10).pace,0);
  assert.equal(sparse.crossing,1);
  assert.equal(sparse.end,null);
  assert.equal(sparse.allowance,0);
  const closed = forecast({...data,today:'2026-04-30',daily:Array(30).fill(2)},7,1,0);
  assert.equal(closed.end,60);
  assert.equal(closed.allowance,null);
  assert.equal(closed.crossing,-1);
});

test('Parallel sessions count a session once per minute across models and include all its calls', () => {
  const row = (bucket,session,spend,calls=1)=>({bucket,session,spend,calls});
  const result = parallelMinutes({minutes:[0,60,120,3600],rows:[
    row(0,'codex:1',12),row(0,'codex:1',5),row(0,'claude-code:1',4),
    row(1,'codex:1',10),row(1,null,100),row(2,null,28),
    row(3,'codex:1',1,3),row(3,'codex:2',3),row(null,'codex:2',1)
  ]});
  assert.equal(result.active[0].sessions.size,2);
  assert.equal(result.active[0].calls,3);
  assert.equal(result.active.length,3);
  assert.equal(result.spend,25);
  assert.deepEqual(result.overlaps,[0,2]);
  assert.equal(result.peak,2);
  assert.equal(result.active[result.peak].time,3600);
});

test('Minute selection preserves gaps and handles a single active minute', () => {
  assert.equal(nearest([100],-20),0);
  assert.equal(nearest([0,60,120,3600],1200),2);
  assert.equal(nearest([0,60,120,3600],3200),3);
  assert.deepEqual(parallelMinutes({minutes:[],rows:[]}).active,[]);
});

test('Session ribbons keep their order and break across missing minutes', () => {
  const minutes = [0, 60, 120, 240];
  const points = [['a','b'], ['b','a'], ['b'], ['b','a']].map((ids, i) => ({
    time: minutes[i], sessions: new Map(ids.map(id => [id, []]))
  }));
  const lanes = sessionLanes(points,'sessions');
  assert.deepEqual(lanes.get('b').runs.map(run => run.map(p => p.lower)), [[1,1,0],[1]]);
  assert.deepEqual(lanes.get('a').times, [0,60,240]);
  assert.equal(lanes.get('a').runs.length, 2);
});

test('Ribbons share boundaries and only allocate calls or cost to active sessions', () => {
  const row = (bucket, session, calls, spend) => ({ bucket, session, calls, spend });
  const {active} = parallelMinutes({minutes:[0,60,120],rows:[
    row(0,'a',2,1), row(0,'b',3,4), row(1,'b',1,2),
    row(2,'a',2,3), row(2,'a',3,1), row(2,'b',1,1)
  ]});
  const calls = sessionLanes(active,'calls');
  assert.deepEqual(calls.get('a').runs.map(run=>run.map(p=>p.upper)), [[2,0],[0,5]]);
  assert.deepEqual(calls.get('b').runs[0].map(p=>p.lower), [2,0,5]);
  const spend = sessionLanes(active,'spend');
  assert.deepEqual(spend.get('b').runs[0].map(p=>p.upper), [5,2,5]);
});
