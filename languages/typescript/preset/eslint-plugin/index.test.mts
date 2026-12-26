import { execFileSync } from 'node:child_process';
import { expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { ENGINE_PLUGIN_RULES } from './engine/engine-rules.mts';
import { nitpickerRules } from './index.mts';

const names = Object.keys(nitpickerRules.rules);

it('describes exactly the rules that the lint pass asks the engine for', () => {
  expect(names.toSorted()).toEqual([...ENGINE_PLUGIN_RULES.keys()].toSorted());
});

it('describes only rules that the engine has', () => {
  const engine = String(findEngine(process.env));
  const listed = execFileSync(engine, ['list-rules', '--language', 'typescript', '--json'], {
    timeout: 60_000,
  });
  const known = new Set(listOf(parseJson(String(listed))).map((rule) => fieldOf(rule, 'id')));

  expect(names.filter((name) => !(known.has(name) || known.has(`nitpicker/${name}`)))).toEqual([]);
});

it('says of every rule what it reports', () => {
  const unexplained = names.filter((name) => {
    const meta = nitpickerRules.rules[name]?.meta;
    return !meta?.docs?.description && Object.keys(meta?.messages ?? {}).length === 0;
  });

  expect(unexplained).toEqual([]);
});
