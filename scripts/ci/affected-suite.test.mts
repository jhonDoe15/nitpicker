import { spawnSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { selectSuiteJobs } from './affected-suite.mts';
import { fieldAt } from '../json/fields.mts';
import { suiteFlag } from '../test-shards/e2e-gates.mts';
import { temporaryRepositories } from '../test-support/temporary-repositories.mts';

const root = path.resolve(import.meta.dirname, '../..');
const NODE_RUN_TIMEOUT_MS = 30_000;

describe('selectSuiteJobs', () => {
  const repoFiles = [
    'core/a.mts',
    'core/a.test.mts',
    'core/b.test.mts',
    'languages/x/y.e2e.test.mts',
  ];
  const contents: Readonly<Record<string, string>> = {
    'core/a.mts': '',
    'core/a.test.mts': "import './a.mts';",
    'core/b.test.mts': '',
    'languages/x/y.e2e.test.mts': `const on = process.env.${suiteFlag('java')} === '1';`,
  };
  const options = {
    areas: { runAll: ['package.json'], runAllRoots: [], setupFiles: {}, rules: [] },
    read: (file: string) => contents[file] ?? '',
  };
  const durations = new Map([['core/a.test.mts', 5]]);

  function pick(
    overrides: Partial<Parameters<typeof selectSuiteJobs>[0]> & { changed?: readonly string[] },
  ): ReturnType<typeof selectSuiteJobs> {
    const changed = overrides.changed ?? ['core/a.mts'];
    return selectSuiteJobs({
      event: 'pull_request',
      labels: ['run-ci'],
      changes: { entries: changed.map((file) => [file]), total: changed.length },
      suite: 'unit',
      shardCount: 3,
      repoFiles,
      durations,
      options,
      ...overrides,
    });
  }

  it('selects the files a change can affect and the shards that hold them', () => {
    expect(pick({})).toEqual({
      run: true,
      reason: '1 of 3 test files can be affected by 1 changed files; 1 of them in the unit suite',
      files: ['core/a.test.mts'],
      shards: [1],
    });
  });

  it('skips a suite that the change cannot affect', () => {
    expect(pick({ suite: 'java' })).toEqual({
      run: false,
      reason: '1 of 3 test files can be affected by 1 changed files; 0 of them in the java suite',
      files: [],
      shards: [],
    });
  });

  it('selects the end-to-end files of the suite', () => {
    expect(pick({ suite: 'java', changed: ['languages/x/y.e2e.test.mts'], shardCount: 2 })).toEqual(
      {
        run: true,
        reason: '1 of 3 test files can be affected by 1 changed files; 1 of them in the java suite',
        files: ['languages/x/y.e2e.test.mts'],
        shards: [1],
      },
    );
  });

  it.each([
    ['a push', { event: 'push' }, 'a push run checks everything'],
    [
      'a run-all-ci label',
      { labels: ['run-ci', 'run-all-ci'] },
      'the pull request has the run-all-ci label, so everything runs',
    ],
    [
      'files that could not be listed',
      { changes: undefined },
      'the list of changed files is incomplete',
    ],
    [
      'an incomplete listing',
      { changes: { entries: [['core/a.mts']], total: 5 } },
      'the list of changed files is incomplete',
    ],
    [
      'a path that configures every test',
      { changed: ['package.json'] },
      'package.json configures how every test runs',
    ],
  ])('runs every test and every shard for %s', (_name, override, reason) => {
    expect(pick(override)).toEqual({
      run: true,
      reason,
      files: undefined,
      shards: [1, 2, 3],
    });
  });
});

function sparseCheckout(workflow: string): string[] {
  const parsed: unknown = parse(
    readFileSync(path.join(root, '.github/workflows', workflow), 'utf8'),
  );
  const sparse = fieldAt(parsed, 'jobs', 'changes', 'steps', 0, 'with', 'sparse-checkout');
  return String(sparse).split('\n').filter(Boolean);
}

function filesUnder(folders: readonly string[]): Record<string, string> {
  return Object.fromEntries(
    folders.flatMap((folder) =>
      readdirSync(path.join(root, folder), { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => {
          const file = path.relative(root, path.join(entry.parentPath, entry.name));
          return [file, readFileSync(path.join(root, file), 'utf8')];
        }),
    ),
  );
}

describe('the changes job of a workflow that selects by its push paths', () => {
  const repository = temporaryRepositories('nitpicker-sparse-');

  it('runs selectWorkflowJobs from its sparse checkout, which holds no test selector', () => {
    const workflow = 'engine.yml';
    const checkout = repository(filesUnder(sparseCheckout(workflow)));
    const script = [
      "const { selectWorkflowJobs } = await import(process.cwd() + '/scripts/ci/affected-jobs.mts');",
      'const outputs = {};',
      'const core = { notice() {}, warning() {}, setOutput(name, value) { outputs[name] = value; } };',
      `await selectWorkflowJobs({ github: {}, context: { eventName: 'push' }, core, workflow: '.github/workflows/${workflow}' });`,
      'console.log(JSON.stringify(outputs));',
    ].join('\n');

    const result = spawnSync(process.execPath, ['--input-type=module', '-e', script], {
      cwd: checkout,
      encoding: 'utf8',
      timeout: NODE_RUN_TIMEOUT_MS,
    });

    expect({ status: result.status, stderr: result.stderr, stdout: result.stdout }).toEqual({
      status: 0,
      stderr: '',
      stdout: '{"run":"true"}\n',
    });
  });
});
