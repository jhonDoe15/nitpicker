import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../../test-runners/typed/test-options.mts';
import { knipReports } from '../knip-run.mts';

const tree = scratchTrees('knip-runs-');

const PROJECT = {
  'package.json': '{"name":"app","private":true}',
  'src/index.ts': "export { used } from './lib';\n",
  'src/lib.ts': 'export const used = 1;\nexport const unused = 2;\n',
};

const CONFIG = { entry: ['src/index.ts'], project: ['src/**/*.ts'] };

const ENTRY_EXPORT_NAMES = ['"name":"unused"', '"name":"used"', '"name":"used"'];

function messageOf(outcome: unknown): string {
  return outcome instanceof Error ? outcome.message : 'not an error';
}

function exportNames(report: unknown): string[] {
  return (JSON.stringify(report).match(/"name":"\w+"/gu) ?? []).toSorted();
}

describe('knip runs in one process', () => {
  it('gives each config the report a separate knip process gives it', () => {
    const project = tree(PROJECT);
    const options = testOptions({ projectRoot: project, liveProjectRoot: project });
    const entryExports = { ...CONFIG, includeEntryExports: true };
    const together = knipReports(options, [CONFIG, entryExports, CONFIG]);
    const apart = [CONFIG, entryExports, CONFIG].map((config) => knipReports(options, [config])[0]);
    expect(together).toEqual(apart);
    expect(exportNames(together[0])).toEqual(['"name":"unused"']);
    expect(exportNames(together[1])).toEqual(ENTRY_EXPORT_NAMES);
  }, 60_000);

  it('keeps the earlier reports and says why a later run failed', () => {
    const project = tree(PROJECT);
    const options = testOptions({ projectRoot: project, liveProjectRoot: project });
    const [normal, broken, skipped] = knipReports(options, [
      CONFIG,
      { ...CONFIG, bogusKey: 1 },
      CONFIG,
    ]);
    expect(exportNames(normal)).toEqual(['"name":"unused"']);
    expect(messageOf(broken)).toMatch(/^knip wrote no report; it printed: .*bogusKey.*$/su);
    expect(messageOf(skipped)).toBe(messageOf(broken));
  }, 60_000);
});
