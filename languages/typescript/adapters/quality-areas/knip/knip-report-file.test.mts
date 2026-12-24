import { existsSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../test-runners/typed/test-options.mts';
import { type KnipProcesses, knipReportOf, knipReports } from './knip-run.mts';
import { SPENT_HOST_STATUS } from './runs/scope/process-marks.mts';
import { WITH_KNIP } from './runs/test-support/hosted-packages.mts';

const tree = scratchTrees('knip-report-file-');

type Request = { readonly arguments_: readonly string[] };

function reportFilesOf({ arguments_ }: Request): string[] {
  return arguments_.slice(1).filter((_, index) => index % 2 === 1);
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

async function reported(report: string | undefined, stdout = '') {
  const project = tree({ 'package.json': '{"name":"app"}' });
  const options = testOptions({
    projectRoot: project,
    liveProjectRoot: project,
    environment: WITH_KNIP,
  });
  const [outcome] = await knipReports(options, [{}], { run: knipWriting([report], stdout) });
  return knipReportOf(outcome);
}

type HostAnswer = Awaited<ReturnType<NonNullable<KnipProcesses['host']>>>;

async function hostedReport(answer: Partial<HostAnswer> | undefined, report?: string) {
  const project = tree({ 'package.json': '{"name":"app"}' });
  const options = testOptions({
    projectRoot: project,
    liveProjectRoot: project,
    environment: WITH_KNIP,
  });
  const [outcome] = await knipReports(options, [{}], {
    host: ({ args }) => {
      knipWriting([report], '')({ arguments_: args });
      return Promise.resolve(
        answer && { status: undefined, signal: undefined, stdout: '', stderr: '', ...answer },
      );
    },
    run: (request) => {
      const [file = ''] = reportFilesOf(request);
      const isLeftOver = existsSync(file);
      return knipWriting([JSON.stringify({ alone: true, isLeftOver })], '')(request);
    },
  });
  return knipReportOf(outcome);
}

describe('the answer of a shared host', () => {
  const hosted = { files: ['hosted'] };
  const alone = { alone: true, isLeftOver: false };

  it.each([0, SPENT_HOST_STATUS])(
    'uses the reports of a host that ends with %i',
    async (status) => {
      await expect(hostedReport({ status }, JSON.stringify(hosted))).resolves.toEqual(hosted);
    },
  );

  it.each([
    ['there is no host', undefined],
    ['the host fails', { status: 1 }],
    ['the host asks for it', { status: 75 }],
    ['the host was killed', { signal: 'SIGKILL' as const }],
  ])('runs knip in its own process and drops earlier reports when %s', async (_, answer) => {
    await expect(hostedReport(answer, JSON.stringify(hosted))).resolves.toEqual(alone);
  });

  it('runs knip in its own process when the host wrote no report', async () => {
    await expect(hostedReport({ status: 0 })).resolves.toEqual(alone);
  });

  it('fails without a second try when the host gave no status', async () => {
    await expect(hostedReport({ stderr: ' no answer in 5 ms\n' })).rejects.toThrow(
      "knip failed on the run's host: no answer in 5 ms",
    );
  });
});

describe('the report knip writes to a file', () => {
  it('reads the report object', async () => {
    await expect(reported('{"files":["src/a.ts"]}')).resolves.toEqual({ files: ['src/a.ts'] });
  });

  it('says what knip printed when it wrote no report', async () => {
    await expect(reported(undefined, '  Unknown option --bad\n')).rejects.toThrow(
      'knip wrote no report; it printed: Unknown option --bad',
    );
    await expect(reported(undefined)).rejects.toThrow(/^knip wrote no report$/u);
  });

  it('removes the config file and the report directory once knip has run', async () => {
    const project = tree({ 'package.json': '{"name":"app"}' });
    const options = testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    });
    const seen: string[] = [];
    await knipReports(options, [{}, {}], {
      run: (request) => {
        seen.push(...request.arguments_.slice(1));
        return knipWriting(['{}', '{}'], '')(request);
      },
    });
    expect(seen.map((file) => existsSync(file))).toEqual([false, false, false, false]);
  });

  it('runs every config in one knip process and reports each run apart', async () => {
    const project = tree({ 'package.json': '{"name":"app"}' });
    const options = testOptions({
      projectRoot: project,
      liveProjectRoot: project,
      environment: WITH_KNIP,
    });
    const requests: Request[] = [];
    const outcomes = await knipReports(options, [{ entry: ['a.ts'] }, { entry: ['b.ts'] }], {
      run: (request) => {
        requests.push(request);
        return knipWriting(['{"files":["a.ts"]}', undefined], 'run 2 failed')(request);
      },
    });
    expect(requests).toHaveLength(1);
    expect(outcomes[0]).toEqual({ files: ['a.ts'] });
    expect(outcomes[1]).toEqual(new Error('knip wrote no report; it printed: run 2 failed'));
  });

  it('says so when knip gave no outcome for a run', () => {
    expect(() => knipReportOf(undefined)).toThrow('knip gave no report');
  });

  it('refuses a report that is not an object', async () => {
    await expect(reported('null')).rejects.toThrow('knip did not report a JSON object');
  });
});
