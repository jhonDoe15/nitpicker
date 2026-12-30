import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { renamedDuplicatesReport } from '../renamed.mts';

const tree = scratchTrees('nitpicker-renamed-roots-');

describe('renamedDuplicatesReport', () => {
  it('runs nothing when none of the configured folders exists', () => {
    const runs: unknown[] = [];

    const result = renamedDuplicatesReport({
      projectRoot: tree({ 'src/a.ts': 'export const a = 1;\n' }),
      config: { path: ['absent'] },
      runJscpd: (run) => runs.push(run),
      environment: {},
    });

    expect([result, runs]).toEqual([undefined, []]);
  });
});
