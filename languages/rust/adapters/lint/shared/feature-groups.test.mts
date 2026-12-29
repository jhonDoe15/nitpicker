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
  it('unites the features of each member and of what a member depends on directly', () => {
    const output = [
      '0base v0.1.0 (/work/base)\tz,a',
      '1serde v1.0.0\tstd',
      '2deeper v1.0.0\tdeep',
      '1base v0.1.0 (/work/base)\tb (*)',
      '0derive v0.1.0 (proc-macro) (/work/derive)\t',
      '',
    ].join('\n');

    const members = new Set(['base', 'derive']);

    expect([...featuresIn(output, members)]).toEqual([
      ['base', 'a,b,z'],
      ['serde', 'std'],
      ['derive', ''],
    ]);
  });
});

describe('featuresIn and a re-export', () => {
  it('counts what a member depends on when only another crate reaches that member', () => {
    const output = [
      '0app v0.1.0 (/work/app)\t',
      '1reexports v0.1.0 (/work/reexports)\t',
      '2serde v1.0.0\tderive',
    ].join('\n');

    const found = featuresIn(output, new Set(['app', 'reexports']));

    expect(found.get('serde')).toBe('derive');
  });
});

describe('groupOf', () => {
  it('keeps apart crates that give a shared dependency other features', () => {
    const own: Readonly<Record<string, string>> = { a: '', b: 'derive' };
    const featuresOf = (selection: readonly string[]): Features =>
      new Map([
        ...selection.map((name) => [name, ''] as const),
        ['serde', selection.map((name) => own[name]).join('')],
      ]);

    const alone = ['a', 'b'].map((name) => ({ name, features: featuresOf([name]) }));
    const unexpected = () => {
      throw new Error('a conflicting group cannot fit');
    };
    expect(groupOf('a', alone, unexpected)).toEqual(['a']);
  });

  it('keeps apart crates that would change the features of one another', () => {
    const names = ['app', 'base', 'cli'];

    const alone = names.map((name) => ({ name, features: unified([name]) }));
    expect(names.map((name) => groupOf(name, alone, unified))).toEqual([
      ['app'],
      ['base', 'cli'],
      ['base', 'cli'],
    ]);
  });
});
