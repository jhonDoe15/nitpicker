import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { KNIP_JSON_REPORTER_VARIABLE, KNIP_REPORT_FILE_VARIABLE } from '../knip-reporter.mts';

const tree = scratchTrees('knip-runs-in-process-');

const OPTIONS_STEP = [
  'export async function createOptions({ args }) {',
  "  if (args.config.endsWith('bad.json')) throw new Error('bad config');",
  "  return { cwd: '/project', includedIssueTypes: ['files'] };",
  '}',
].join('\n');
const RUN_STEP = 'export async function run() { return { results: { files: [] } }; }';
const JSON_REPORTER =
  'export default function report(input) { process.stdout.write(JSON.stringify(input)); }';

function dist(files: Readonly<Record<string, string>> = {}): string {
  return tree({
    'util/create-options.js': OPTIONS_STEP,
    'run.js': RUN_STEP,
    'reporters/json.js': JSON_REPORTER,
    ...files,
  });
}

async function runWith(folder: string, files: readonly string[]): Promise<string[]> {
  const written: string[] = [];
  vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
    written.push(String(chunk));
    return true;
  });
  vi.stubEnv(KNIP_REPORT_FILE_VARIABLE, '');
  vi.stubEnv(KNIP_JSON_REPORTER_VARIABLE, path.join(folder, 'reporters/json.js'));
  const argv = process.argv;
  process.argv = [
    process.execPath,
    path.join(import.meta.dirname, 'knip-runs.mts'),
    folder,
    ...files,
  ];
  vi.resetModules();
  try {
    await import('./knip-runs.mts');
  } finally {
    process.argv = argv;
  }
  return written;
}

describe('the knip runs process', () => {
  const exitCode = process.exitCode;

  afterEach(() => {
    process.exitCode = exitCode;
    vi.unstubAllEnvs();
    vi.restoreAllMocks();
  });

  it('writes one report for each config and exits cleanly', async () => {
    const folder = dist();
    const reports = [path.join(folder, 'one.report.json'), path.join(folder, 'two.report.json')];

    const written = await runWith(folder, [
      'one.json',
      reports[0] ?? '',
      'two.json',
      reports[1] ?? '',
      'dangling.json',
    ]);

    const reported = reports.map((file) => parseJson(readFileSync(file, 'utf8')));
    const input = {
      files: [],
      report: ['files'],
      cwd: '/project',
      options: '',
      preprocessorOptions: '',
    };
    expect([written, process.exitCode, reported]).toEqual([[], 0, [input, input]]);
  });

  it('stops at the first config knip fails on and says why', async () => {
    const folder = dist();
    const reports = ['one.report.json', 'two.report.json'].map((name) => path.join(folder, name));

    const written = await runWith(folder, [
      'bad.json',
      reports[0] ?? '',
      'two.json',
      reports[1] ?? '',
    ]);

    expect([written.length, written[0]?.startsWith('Error: bad config'), process.exitCode]).toEqual(
      [1, true, 0],
    );
    expect(reports.map((file) => existsSync(file))).toEqual([false, false]);
  });

  it('stops when a report cannot be written', async () => {
    const folder = dist({ 'reporters/json.js': 'export default 1;' });
    const report = path.join(folder, 'one.report.json');

    const written = await runWith(folder, ['one.json', report, 'two.json', report]);

    expect([written.length, existsSync(report)]).toEqual([1, false]);
    expect(written[0]?.split('\n', 1)).toEqual([
      'TypeError: knip has no JSON reporter to write the report file with',
    ]);
  });

  it('says where knip could not be loaded from and runs nothing', async () => {
    const folder = dist({ 'run.js': 'export const run = 1;' });

    const written = await runWith(folder, ['one.json', 'one.report.json']);

    expect(written).toHaveLength(1);
    expect(written[0]?.startsWith(`Error: knip could not be loaded from ${folder}\n`)).toBe(true);
  });

  it('runs nothing without a knip folder', async () => {
    const written = await runWith('', []);

    expect([
      written.length,
      written[0]?.startsWith('Error: knip could not be loaded from \n'),
    ]).toEqual([1, true]);
  });
});
