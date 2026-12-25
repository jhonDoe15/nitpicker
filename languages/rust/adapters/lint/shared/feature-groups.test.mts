import { describe, expect, it } from 'vitest';
import { featuresIn, groupOf, type Features } from './feature-groups.mts';

const SELECTED: Readonly<Record<string, Features>> = {
  app: new Map([
    ['app', ''],
    ['base', 'extra'],
  ]),
  base: new Map([['base', '']]),
  cli: new Map([
    ['cli', ''],
    ['base', ''],
  ]),
};

function unified(selection: readonly string[]): Features {
  const found = new Map<string, string>();
  for (const name of selection) {
    for (const [member, features] of SELECTED[name] ?? []) {
      found.set(member, features === '' ? (found.get(member) ?? '') : features);
    }
  }
  return found;
}

describe('featuresIn', () => {
  it('unites the features of each member over its lines and leaves other packages out', () => {
    const output = [
      'base v0.1.0 (/work/base)\tz,a',
      'serde v1.0.0\tstd',
      'base v0.1.0 (/work/base)\tb (*)',
      'derive v0.1.0 (proc-macro) (/work/derive)\t',
      '',
    ].join('\n');

    expect([...featuresIn(output, new Set(['base', 'derive']))]).toEqual([
      ['base', 'a,b,z'],
      ['derive', ''],
    ]);
  });
});

describe('groupOf', () => {
  it('keeps apart crates that would change the features of one another', () => {
    const names = ['app', 'base', 'cli'];

    expect(names.map((name) => groupOf(name, names, unified))).toEqual([
      ['app'],
      ['base', 'cli'],
      ['base', 'cli'],
    ]);
  });
});
