import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { runNodeTool } from '../../typed/tooling.mts';
import { knipConfigFile, knipReports } from '../knip-run.mts';
import { KNIP_JSON_REPORTER_VARIABLE, KNIP_REPORT_FILE_VARIABLE } from '../knip-reporter.mts';
import { WITH_KNIP } from './test-support/hosted-packages.mts';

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

const KNIP_DIST = path.dirname(fileURLToPath(import.meta.resolve('knip')));
const FILE_REPORTER = fileURLToPath(new URL('../knip-reporter.mts', import.meta.url));

function cliReport(project: string, config: typeof CONFIG): unknown {
  const file = knipConfigFile(project, config, 'cli-knip');
  writeFileSync(file.path, file.text);
  const report = path.join(project, 'cli-report.json');
  runNodeTool({
    options: testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    }),
    absoluteToolPath: path.join(KNIP_DIST, 'cli.js'),
    arguments_: ['--config', file.path, '--reporter', FILE_REPORTER],
    environment: {
      [KNIP_JSON_REPORTER_VARIABLE]: path.join(KNIP_DIST, 'reporters', 'json.js'),
      [KNIP_REPORT_FILE_VARIABLE]: report,
    },
    acceptedStatuses: [0, 1],
  });
  return parseJson(readFileSync(report, 'utf8'));
}

describe('knip runs in one process', () => {
  it("gives the report knip's own CLI writes for the same config", async () => {
    const project = tree(PROJECT);
    const options = testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    });
    expect(await knipReports(options, [CONFIG])).toEqual([cliReport(project, CONFIG)]);
  }, 60_000);

  it('gives each config the report a separate knip process gives it', async () => {
    const project = tree(PROJECT);
    const options = testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    });
    const entryExports = { ...CONFIG, includeEntryExports: true };
    const together = await knipReports(options, [CONFIG, entryExports, CONFIG]);
    const apart = await Promise.all(
      [CONFIG, entryExports, CONFIG].map((config) => knipReports(options, [config])),
    );
    expect(together).toEqual(apart.flat());
    expect(exportNames(together[0])).toEqual(['"name":"unused"']);
    expect(exportNames(together[1])).toEqual(ENTRY_EXPORT_NAMES);
  }, 60_000);

  it('keeps the earlier reports and says why a later run failed', async () => {
    const project = tree(PROJECT);
    const options = testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    });
    const [normal, broken, skipped] = await knipReports(options, [
      CONFIG,
      { ...CONFIG, bogusKey: 1 },
      CONFIG,
    ]);
    expect(exportNames(normal)).toEqual(['"name":"unused"']);
    expect(messageOf(broken)).toMatch(/^knip wrote no report; it printed: .*bogusKey.*$/su);
    expect(messageOf(skipped)).toBe(messageOf(broken));
  }, 60_000);
});
