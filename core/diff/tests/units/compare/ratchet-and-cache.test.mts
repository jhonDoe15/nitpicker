import { describe, expect, it } from 'vitest';
import { keepsBaseSpans } from '../../../comparison/ratchet/line-spans.mts';
import { isOnLoneInsertedLine } from '../../../comparison/ratchet/touched-code.mts';
import { holdRatchetedFindings } from '../../../comparison/ratchet/ratchet.mts';
import { baseMoves } from '../../../comparison/fingerprint.mts';
import { withComparisonKeys } from '../../../cache/keys/comparison-keys.mts';
import { isCacheable, runBaseWithCache } from '../../../cache/entries/run-with-cache.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { called } from '../test-support/called.mts';

const ratcheted = (ratchet: Readonly<Record<string, unknown>>) => ({
  tool: 't',
  rule: 'r',
  path: 'src',
  identity: 'i',
  message: 'm',
  classification: 'enforceable',
  location: { line: 3 },
  ratchet: { key: 'k', value: 1, ...ratchet },
});

describe('a ratcheted finding', () => {
  const span = (path: string) => ({ path, startLine: 1, endLine: 2 });

  it('does not keep lines of a file the base finding had none in', () => {
    const changed = { changedLines: new Map() };

    expect(
      keepsBaseSpans(
        ratcheted({ mustKeepUnchangedLines: [span('a')] }),
        ratcheted({ mustKeepUnchangedLines: [span('b')] }),
        { touchedCode: changed, renames: new Map() },
      ),
    ).toBe(false);
  });

  it('is not on a lone inserted line when nothing was inserted', () => {
    const touched = { changedLines: new Map([['src', { added: false, ranges: [] }]]) };

    expect(isOnLoneInsertedLine(ratcheted({}), touched)).toBe(false);
  });

  it('is new when its folder did not move', () => {
    const held = holdRatchetedFindings({
      newFindings: [ratcheted({ key: 'other', pathIsFolder: true })],
      unmatchedBase: [ratcheted({ pathIsFolder: true })],
      moves: baseMoves(new Map()),
      touchedCode: undefined,
    });

    expect(held.heldFindings).toStrictEqual([]);
    expect(held.newFindings).toHaveLength(1);
  });
});

describe('comparison keys', () => {
  it('rejects a configuration hash resolver that is not a function', () => {
    const [keyed] = withComparisonKeys(
      [{ comparisonKey: () => 'key', resolveConfigurationHash: 'x' }],
      { touchedPaths: [], headRoot: '.', quick: false },
    );
    const resolve: unknown = fieldOf(keyed, 'resolveConfigurationHash');

    expect(() => called(resolve, '.')).toThrow(
      new TypeError('resolveConfigurationHash is not a function'),
    );
  });
});

describe('cached base runs', () => {
  it('can cache a report whose dependency did not run', () => {
    expect(
      isCacheable({ name: 'crap', dependencies: ['coverage'] }, undefined, { toolErrors: [] }),
    ).toBe(true);
  });

  it('runs the dependencies of an analyzer that missed, and only those in the catalog', async () => {
    const analyzers = [{ name: 'crap', dependencies: ['coverage', 'gone'] }, { name: 'coverage' }];
    const ran: unknown[] = [];

    await runBaseWithCache({
      cache: {
        read: (analyzer) =>
          fieldOf(analyzer, 'name') === 'coverage' ? { findings: [] } : undefined,
        write: () => true,
      },
      analyzers,
      resolveContext: { liveProjectRoot: '.', policyRoot: '.' },
      run: (running) => {
        ran.push(...running.map((analyzer) => fieldOf(analyzer, 'name')));
        return { reports: new Map(), timings: new Map(), toolErrors: [] };
      },
    });

    expect(ran).toStrictEqual(['crap', 'coverage']);
  });
});
