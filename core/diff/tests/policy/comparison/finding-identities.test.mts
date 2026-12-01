import { describe, expect, it } from 'vitest';
import { compareFindings } from '../../../comparison/test-support/typed-compare.mts';
import { parseFinding } from '../../../comparison/finding-schema.mts';
import { canonicalCycleIdentity } from '../../../comparison/fingerprint.mts';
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

  it('canonicalizes equivalent cycle traversal order', () => {
    const first = canonicalCycleIdentity([
      { source: 'src/a.ts', target: 'src/b.ts' },
      { source: 'src/b.ts', target: 'src/c.ts' },
      { source: 'src/c.ts', target: 'src/a.ts' },
    ]);
    const second = canonicalCycleIdentity([
      { source: './src/c.ts', target: './src/a.ts' },
      { source: './src/a.ts', target: './src/b.ts' },
      { source: './src/b.ts', target: './src/c.ts' },
    ]);

    expect(first).toBe(second);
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
