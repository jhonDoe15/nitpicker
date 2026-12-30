import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { ExceptionEntry } from '../../../exceptions/finding-exceptions.mts';
import { sharedFactFindings } from '../../facts/evaluate.mts';

type Item = { readonly id: string; readonly absent?: true };
type Lists = {
  readonly types?: readonly Item[];
  readonly callables?: readonly Item[];
  readonly tests?: readonly string[];
};
type Case = Lists & {
  readonly name: string;
  readonly rule: string;
  readonly like?: string;
  readonly protocols?: readonly object[];
  readonly exceptions?: readonly ExceptionEntry[];
  readonly findings: readonly unknown[];
};

const { cases: CASES }: { readonly cases: readonly Case[] } = JSON.parse(
  readFileSync(new URL('design-cases.json', import.meta.url), 'utf8'),
);
const FILE = 'file';

function changed(base: readonly Item[] = [], changes: readonly Item[] = []): object[] {
  const byId = new Map(base.map((item) => [item.id, item]));
  for (const change of changes) {
    byId.set(change.id, { ...byId.get(change.id), ...change });
  }
  return [...byId.values()]
    .filter(({ absent }) => absent !== true)
    .map((item) => Object.fromEntries(Object.entries(item).filter(([, value]) => value !== null)));
}

function complete(items: readonly object[], line: number): object[] {
  return items.map((item) => ({
    [FILE]: String(Reflect.get(item, 'id')).split('#')[0],
    line,
    exported: true,
    ...item,
  }));
}

function factsOf({
  name: _name,
  rule,
  like,
  types,
  callables,
  tests,
  ...lists
}: Omit<Case, 'findings'>): object {
  const base = CASES.find((other) => other.rule === rule && other.name === like);
  const testFiles = tests ?? base?.tests ?? [];
  const facts = {
    types: complete(changed(base?.types, types), 1),
    callables: complete(changed(base?.callables, callables), 2),
  };
  const listed = [...facts.types, ...facts.callables, ...Object.values(lists).flat()];
  const files = new Set(listed.map((item) => Reflect.get(Object(item), FILE)));
  return {
    ...lists,
    ...facts,
    modules: [...files]
      .filter((file) => typeof file === 'string')
      .map((file) => ({ file, role: testFiles.includes(file) ? 'test' : 'production' })),
    packages: [],
  };
}

describe('the design rules that the engine judges too', () => {
  it.each(CASES)('$rule: $name', ({ protocols, exceptions = [], findings, ...facts }) => {
    const found = sharedFactFindings(factsOf(facts), {
      language: 'typescript',
      analyzerName: 'structure',
      rules: [facts.rule],
      policy: { exceptions, ...(protocols === undefined ? {} : { protocols }) },
    });

    expect(JSON.parse(JSON.stringify(found))).toEqual(findings);
  });
});
