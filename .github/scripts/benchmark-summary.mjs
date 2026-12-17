import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const path = 'costs/pricing-upstream.json';
const previous = JSON.parse(execFileSync('git',['show','HEAD:'+path],{encoding:'utf8',maxBuffer:16*1024*1024})).benchmarks;
const current = JSON.parse(readFileSync(path,'utf8')).benchmarks;
const rows = book => [...book.scores, ...(book.additional_scores ?? [])];
const key = row => JSON.stringify([row.suite,row.model,row.effort]);
const targets = scores => new Set(scores.map(row=>row.target));
const old = rows(previous), next = rows(current);
const before = new Map(old.map(row=>[key(row),row]));
const added = (a,b) => [...a].filter(id=>!b.has(id)).sort()
  .map(id=>id.replace(/[^a-zA-Z0-9_.-]/g,'')).join(', ') || '—';
console.log('## Model benchmark refresh\n');
console.log('Newly covered models —',added(targets(next),targets(old)));
console.log('\nModels that lost coverage —',added(targets(old),targets(next)));
console.log('\n| Suite | Models | Configurations | Scores updated | Latest date |');
console.log('| --- | ---: | ---: | ---: | --- |');
for (const suite of ['coding','long_agentic','mirrorcode','arena','terminal','aider','frontier']) {
  const scores=next.filter(row=>row.suite===suite);
  if (!scores.length) throw new Error('Missing suite '+suite);
  const changed=scores.filter(row=>before.has(key(row)) && before.get(key(row)).score!==row.score);
  const date=scores.map(row=>row.date).sort().at(-1);
  console.log('|',suite,'|',targets(scores).size,'|',scores.length,'|',changed.length,'|',date,'|');
}
console.log('\nFrontierCode uses the snapshot date. LiveBench editions are tracked separately.');
