import { readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../diff/git/test-support/fixture-files.mts';
import { serviceMonorepoFiles } from '../../test-support/service-monorepo.mts';
import {
  useMonorepoFixtures,
  violation,
  type MonorepoRun,
} from '../../test-support/monorepo-harness.mts';
import { statusList } from '../../test-support/status-list.mts';
import { diskHint } from '../../../../../shared/messages/disk/disk-hint.mts';
import { loadLanguages } from '../../../../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go']);

const { repository, run } = useMonorepoFixtures();

const WORKER = checkoutModulePath(
  path.join(import.meta.dirname, '../../execution/test-support/project-worker.mjs'),
);

const RECORDING_WORKER = checkoutModulePath(
  path.join(import.meta.dirname, '../../execution/test-support/job-recording-worker.mjs'),
);

function monorepo() {
  return repository(serviceMonorepoFiles());
}

function comparable(result: MonorepoRun) {
  return {
    exitCode: result.exitCode,
    out: result.out
      .replaceAll(result.reports, '<reports>')
      .replaceAll(/\d+(?:\.\d+)?m?s\b/gu, '<t>'),
    projects: result.json('summary.json').projects,
  };
}

describe('projects run at once', () => {
  it('prints the same blocks, summary and exit code as a run one project at a time', async () => {
    const root = monorepo();
    writeFiles(root, {
      'web/src/a.ts': violation('web-finding'),
      'api/src/b.py': 'B = 2\n',
      'tools/app/src/App.java': 'class App { }\n',
    });

    const sequential = await run(root, ['--jobs', '1']);
    const parallel = await run(root, ['--jobs', '3'], { projectWorker: WORKER });

    expect(sequential.exitCode).toBe(1);
    expect(sequential.headings).toEqual([
      '== web (typescript) ==',
      '== api (python) ==',
      '== tools/app (java) ==',
    ]);
    expect(comparable(parallel)).toEqual(comparable(sequential));
  });

  it('names the shared typed server, run hosts, core share and working tree in each project job', async () => {
    const root = monorepo();
    writeFiles(root, { 'web/src/a.ts': 'export const a = 2;\n', 'api/src/b.py': 'B = 2\n' });
    const jobs = path.join(root, '..', `${path.basename(root)}-jobs.jsonl`);

    await run(root, ['--jobs', '2'], {
      projectWorker: RECORDING_WORKER,
      environment: { NITPICKER_ENGINE: process.execPath, NITPICKER_TEST_JOBS: jobs },
    });

    const lines = readFileSync(jobs, 'utf8')
      .split('\n')
      .filter((line) => line !== '');
    rmSync(jobs);
    expect(lines).toHaveLength(2);
    expect(lines.every((line) => line.includes('"NITPICKER_RUN_HOSTS":"'))).toBe(true);
    expect(lines.every((line) => line.includes('"NITPICKER_TYPED_SERVER":"'))).toBe(true);
    expect(lines.every((line) => line.includes('"NITPICKER_PROJECT_CORES":"4"'))).toBe(true);
    expect(lines.every((line) => line.includes('"NITPICKER_RUN_WORKING_TREE":"'))).toBe(true);
  });

  it('reports a project whose worker stopped as an error of that project only', async () => {
    const root = monorepo();
    writeFiles(root, { 'web/src/a.ts': 'export const a = 2;\n', 'api/src/b.py': 'B = 2\n' });

    const result = await run(root, ['--jobs', '2'], {
      projectWorker: path.join(
        import.meta.dirname,
        '../../execution/test-support/missing-worker.mjs',
      ),
    });

    expect(result.exitCode).toBe(2);
    expect(statusList(result)).toEqual(['error', 'error', 'skipped']);
    expect(result.err.split('\n').filter((line) => line.startsWith('nitpicker failed'))).toEqual([
      'nitpicker failed in web: the project run stopped with exit 1 before it finished',
      'nitpicker failed in api: the project run stopped with exit 1 before it finished',
    ]);
  });
  it('runs each project in the built-in project worker', async () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['web', 'api'] }),
      'web/package.json': '{"name":"web","version":"1.0.0"}\n',
      'web/nitpicker.config.json': '{ broken\n',
      'api/package.json': '{"name":"api","version":"1.0.0"}\n',
      'api/nitpicker.config.json': '{ broken\n',
    });

    const result = await run(root, ['--jobs', '2'], { builtInAnalyzers: true });

    expect(result.exitCode).toBe(2);
    expect(statusList(result)).toEqual(['error', 'error']);
    expect(result.err.split('\n').filter((line) => line.startsWith('nitpicker failed'))).toEqual(
      ['web', 'api'].map(
        (name) =>
          `nitpicker failed in ${name}: nitpicker.config.json is not valid JSON: ` +
          "Expected property name or '}' in JSON at position 2 (line 1 column 3)",
      ),
    );
  });
  it('fails the run with the error of a project whose launch broke', async () => {
    const root = monorepo();
    writeFiles(root, { 'web/src/a.ts': 'export const a = 2;\n', 'api/src/b.py': 'B = 2\n' });
    const progress = {
      write: () => {
        throw new Error('progress stream closed');
      },
    };

    const result = await run(root, ['--jobs', '2'], { projectWorker: WORKER, progress });

    expect(result.exitCode).toBe(2);
    expect(result.err).toBe('nitpicker failed: progress stream closed\n');
  });

  it('says what to free when a launch broke on a full disk', async () => {
    const root = monorepo();
    writeFiles(root, { 'web/src/a.ts': 'export const a = 2;\n', 'api/src/b.py': 'B = 2\n' });
    const full = new Error('ENOSPC: No space left on device');
    const progress = {
      write: () => {
        throw full;
      },
    };

    const result = await run(root, ['--jobs', '2'], { projectWorker: WORKER, progress });

    expect(result.err).toBe(`nitpicker failed: ${full.message}\n${String(diskHint(full))}\n`);
  });

  it('refuses a --jobs value that is not a whole number of projects', async () => {
    const result = await run(monorepo(), ['--jobs', '0']);

    expect(result.exitCode).toBe(2);
    expect(result.err).toBe(
      'nitpicker failed: --jobs takes a whole number of projects to run at once, 1 or more, not 0\n',
    );
  });
});
