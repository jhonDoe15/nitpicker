import { existsSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../test-runners/typed/test-options.mts';
import { knipReport } from './knip-run.mts';
import { KNIP_REPORT_FILE_VARIABLE } from './knip-reporter.mts';

const tree = scratchTrees('knip-report-file-');

function knipWriting(report: string | undefined, stdout: string) {
  return ({ environment }: { readonly environment?: Readonly<Record<string, string>> }) => {
    const file = environment?.[KNIP_REPORT_FILE_VARIABLE];
    if (report !== undefined && file !== undefined) {
      writeFileSync(file, report);
    }
    return { stdout };
  };
}

function reported(report: string | undefined, stdout = '') {
  const project = tree({ 'package.json': '{"name":"app"}' });
  const options = testOptions({ projectRoot: project, liveProjectRoot: project });
  return () => knipReport(options, {}, knipWriting(report, stdout));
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
    knipReport(options, {}, (request) => {
      const args = request.arguments_ ?? [];
      const reportFile = request.environment?.[KNIP_REPORT_FILE_VARIABLE] ?? '';
      seen.push(args[args.indexOf('--config') + 1] ?? '', reportFile);
      writeFileSync(reportFile, '{}');
      return { stdout: '' };
    });
    expect(seen.map((file) => existsSync(file))).toEqual([false, false]);
  });

  it('refuses a report that is not an object', () => {
    expect(reported('null')).toThrow('knip did not report a JSON object');
  });
});
