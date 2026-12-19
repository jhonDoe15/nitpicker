import { existsSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../test-runners/typed/test-options.mts';
import { knipReportOf, knipReports } from './knip-run.mts';

const tree = scratchTrees('knip-report-file-');

type Request = { readonly arguments_: readonly string[] };

function reportFilesOf({ arguments_ }: Request): string[] {
  return arguments_.slice(2).filter((_, index) => index % 2 === 1);
}

function knipWriting(reports: readonly (string | undefined)[], stdout: string) {
  return (request: Request) => {
    for (const [index, file] of reportFilesOf(request).entries()) {
      const report = reports[index];
      if (report !== undefined) {
        writeFileSync(file, report);
      }
    }
    return { stdout };
  };
}

function reported(report: string | undefined, stdout = '') {
  const project = tree({ 'package.json': '{"name":"app"}' });
  const options = testOptions({ projectRoot: project, liveProjectRoot: project });
  return () => knipReportOf(knipReports(options, [{}], knipWriting([report], stdout))[0]);
}

describe('the report knip writes to a file', () => {
  it('reads the report object', () => {
    expect(reported('{"files":["src/a.ts"]}')()).toEqual({ files: ['src/a.ts'] });
  });

  it('says what knip printed when it wrote no report', () => {
    expect(reported(undefined, '  Unknown option --bad\n')).toThrow(
      'knip wrote no report; it printed: Unknown option --bad',
    );
    expect(reported(undefined)).toThrow(/^knip wrote no report$/u);
  });

  it('removes the config file and the report directory once knip has run', () => {
    const project = tree({ 'package.json': '{"name":"app"}' });
    const options = testOptions({ projectRoot: project, liveProjectRoot: project });
    const seen: string[] = [];
    knipReports(options, [{}, {}], (request) => {
      seen.push(...request.arguments_.slice(2));
      return knipWriting(['{}', '{}'], '')(request);
    });
    expect(seen.map((file) => existsSync(file))).toEqual([false, false, false, false]);
  });

  it('runs every config in one knip process and reports each run apart', () => {
    const project = tree({ 'package.json': '{"name":"app"}' });
    const options = testOptions({ projectRoot: project, liveProjectRoot: project });
    const requests: Request[] = [];
    const outcomes = knipReports(options, [{ entry: ['a.ts'] }, { entry: ['b.ts'] }], (request) => {
      requests.push(request);
      return knipWriting(['{"files":["a.ts"]}', undefined], 'run 2 failed')(request);
    });
    expect(requests).toHaveLength(1);
    expect(outcomes[0]).toEqual({ files: ['a.ts'] });
    expect(outcomes[1]).toEqual(new Error('knip wrote no report; it printed: run 2 failed'));
  });

  it('says so when knip gave no outcome for a run', () => {
    expect(() => knipReportOf(undefined)).toThrow('knip gave no report');
  });

  it('refuses a report that is not an object', () => {
    expect(reported('null')).toThrow('knip did not report a JSON object');
  });
});
