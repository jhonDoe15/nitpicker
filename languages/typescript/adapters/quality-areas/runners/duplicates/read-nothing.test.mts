import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { requireSourcesRead } from './read-nothing.mts';

const tree = scratchTrees('duplicates-read-nothing-');

const NOTHING_READ = { statistics: { total: { sources: 0 } } };

function check(probed: unknown): void {
  requireSourcesRead({
    projectRoot: tree({ 'src/a.ts': 'export const a = 1;\n' }),
    config: { path: ['src'], format: ['typescript'], ignore: [] },
    report: NOTHING_READ,
    scanEveryFile: () => probed,
  });
}

describe('a duplicate check that reads no file', () => {
  it('fails, naming what it should have read, where there is code', () => {
    expect(() => {
      check(NOTHING_READ);
    }).toThrow('jscpd read none of the 1 source files under src (src/a.ts)');
  });

  it('passes where the files are only too small to hold a copy', () => {
    expect(() => {
      check({ statistics: { total: { sources: 1 } } });
    }).not.toThrow();
  });
});
