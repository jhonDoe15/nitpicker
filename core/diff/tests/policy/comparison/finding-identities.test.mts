import { describe, expect, it } from 'vitest';
import { compareFindings } from '../../../comparison/test-support/typed-compare.mts';
import { parseFinding } from '../../../comparison/finding-schema.mts';
import { comparisonKey } from '../../../comparison/fingerprint.mts';
import { finding } from '../../../execution/test-support/analyzer-findings.mts';

describe('quality diff finding identities', () => {
  it('holds a near-duplicate when the same untouched function switches report sides', () => {
    const base = finding({
      tool: 'structure',
      rule: 'near-duplicate',
      path: 'src/z.ts',
      symbol: 'oldCopy',
      identity: 'near-duplicate:src/b.ts#shared|src/z.ts#oldCopy',
    });
    const head = {
      ...base,
      path: 'src/b.ts',
      symbol: 'shared',
      identity: 'near-duplicate:src/a.ts#newCopy|src/b.ts#shared',
    };
    const compare = (editedPath: string) =>
      compareFindings({
        baseFindings: [base],
        headFindings: [head],
        touchedCode: {
          changedLines: new Map([[editedPath, { added: false, ranges: [[1, 2]] }]]),
          isStrictRule: () => false,
        },
      });

    expect(compare('src/unrelated.ts').unchangedFindings).toEqual([head]);
    expect(compare('src/z.ts').resolvedFindings).toEqual([]);
    expect(compare('src/a.ts').newFindings).toEqual([head]);
    expect(compare('src/b.ts').newFindings).toEqual([head]);
  });

  describe('for groups of copies, each with one report', () => {
    const groupOf = (group: string) => {
      const names = group.replace('+', '');
      const rule = names === group ? 'near-duplicate' : 'near-duplicate-run';
      const last = names.slice(-1);
      return finding({
        tool: 'structure',
        rule: 'near-duplicate',
        path: `src/${last}.ts`,
        symbol: 'load',
        identity: `${rule}:${Array.from(names, (name) => `src/${name}.ts#load`).join('|')}`,
      });
    };
    const compare = (
      edited: string,
      { base, head, renames = {} }: { base: string[]; head: string[]; renames?: object },
    ) => {
      const { newFindings } = compareFindings({
        baseFindings: base.map(groupOf),
        headFindings: head.map(groupOf),
        baseToHeadRenames: new Map(
          Object.entries(renames).map(([from, to]) => [`src/${from}.ts`, `src/${String(to)}.ts`]),
        ),
        touchedCode: {
          changedLines: new Map(
            Array.from(edited, (name) => [`src/${name}.ts`, { added: false, ranges: [[1, 2]] }]),
          ),
          isStrictRule: () => false,
        },
      });
      return newFindings.map(({ identity }) =>
        Array.from(identity.matchAll(/(\w)\.ts/gu), ([, name]) => name).join(''),
      );
    };

    it.each([
      ['a new copy that sorts first', 'a', { base: ['bcd'], head: ['abcd'] }, ['abcd']],
      ['a new copy that sorts last', 'd', { base: ['abc'], head: ['abcd'] }, ['abcd']],
      ['a new copy of one whose old copy is gone', 'a', { base: ['bc'], head: ['ac'] }, ['ac']],
      ['a pair no edit explains', 'z', { base: ['ab'], head: ['ab', 'cd'] }, ['cd']],
      ['a run pasted beside another one', 'a', { base: ['ab+', 'bc+'], head: ['abc+'] }, ['abc']],
      ['two groups that an edit joined', 'c', { base: ['ab', 'cd'], head: ['abcd'] }, ['abcd']],
    ])('counts %s once', (_case, edited, findings, expected) => {
      expect(compare(edited, findings)).toEqual(expected);
    });

    it.each([
      ['the first copy is gone', 'a', { base: ['abcd'], head: ['bcd'] }],
      ['the last copy is gone', 'd', { base: ['abcd'], head: ['abc'] }],
      ['an edit splits a group', 'c', { base: ['abcd'], head: ['ab', 'acd'] }],
      [
        'an edit leaves out one copy of a run',
        'a',
        { base: ['abc+', 'cd+'], head: ['bc+', 'cd+'] },
      ],
      [
        'an edit joins runs whose functions were all named together',
        'a',
        { base: ['ab+', 'bc+', 'ac+'], head: ['abc+'] },
      ],
      ['a whole copy becomes a shared run', 'a', { base: ['abc'], head: ['ab+', 'bc'] }],
      [
        'a group with an exact match held the pair',
        'z',
        { base: ['abc+', 'ad+'], head: ['abc+', 'bc+'] },
      ],
      ['an edit joins pairs with a shared function', 'b', { base: ['ab', 'ac'], head: ['abc'] }],
      [
        'a file with an edited copy is renamed',
        'z',
        { base: ['abc'], head: ['bz'], renames: { a: 'z' } },
      ],
    ])('counts nothing when %s', (_case, edited, findings) => {
      expect(compare(edited, findings)).toEqual([]);
    });
  });

  it('canonicalizes equivalent cycle traversal order', () => {
    const cycle = (identity: string) =>
      comparisonKey(
        parseFinding(finding({ path: 'src/a.ts', identity, tool: 'structure', rule: 'cycle' })),
      );

    expect(cycle('cycle:src/c.ts>src/a.ts>src/b.ts')).toBe(
      cycle('cycle:src/a.ts>src/b.ts>src/c.ts'),
    );
  });
  it('keeps a feature finding when its importer is renamed and the target feature folder moves', () => {
    const base = finding({
      tool: 'coupling',
      rule: 'feature-cycle',
      path: 'src/features/billing/invoice.py',
      identity: 'src/features/shipping|feature-cycle',
    });
    const head = {
      ...base,
      path: 'src/features/billing/documents/invoice.py',
      identity: 'src/modules/shipping|feature-cycle',
    };

    const comparison = compareFindings({
      baseFindings: [base],
      headFindings: [head],
      baseToHeadRenames: new Map([
        ['src/features/billing/invoice.py', 'src/features/billing/documents/invoice.py'],
      ]),
      baseToHeadDirectories: new Map([['src/features/shipping', 'src/modules/shipping']]),
    });

    expect(comparison.newFindings).toEqual([]);
    expect(comparison.unchangedFindings).toHaveLength(1);
  });
  it('does not match different metric names under one descriptive identity', () => {
    const base = finding({
      path: 'src/main/fixture.ts',
      classification: 'descriptive',
      metric: { name: 'fanIn', value: 2 },
    });
    const head = { ...base, metric: { name: 'fanOut', value: 2 } };

    const comparison = compareFindings({
      baseFindings: [base],
      headFindings: [head],
    });

    expect(comparison.changedMetrics).toEqual([]);
    expect(comparison.newFindings).toHaveLength(1);
    expect(comparison.resolvedFindings).toHaveLength(1);
  });
  it('rejects analyzer paths outside the analyzed project', () => {
    expect(() => parseFinding(finding({ path: '../outside.ts' }))).toThrow(
      /must stay within the analyzed project/,
    );
  });
});
