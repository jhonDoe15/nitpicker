import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import {
  type ChangedFile,
  type Changes,
  type WorkflowScript,
  matchesPaths,
  pushPaths,
  selectJobs,
  selectSuiteJobs,
  selectWorkflowJobs,
} from './affected-jobs.mts';
import { fieldAt, fieldsOf, listOf } from '../json/fields.mts';

const root = path.resolve(import.meta.dirname, '../..');
const workflowsDirectory = path.join(root, '.github/workflows');
const workflows = readdirSync(workflowsDirectory)
  .filter((name) => name.endsWith('.yml'))
  .map((name) => {
    const text = readFileSync(path.join(workflowsDirectory, name), 'utf8');
    const parsed: unknown = parse(text);
    return { name, text, parsed };
  });
const selecting = workflows.filter(
  ({ parsed }) => fieldAt(parsed, 'jobs', 'changes') !== undefined,
);

function workflowNamed(name: string): { name: string; text: string; parsed: unknown } {
  const found = workflows.find((workflow) => workflow.name === name);
  if (found === undefined) {
    throw new Error(`no workflow named ${name}`);
  }
  return found;
}

const PATTERNS = ['core/**', 'languages/java/**', 'package.json', '.github/workflows/java-e2e.yml'];

function changes(...entries: (string | string[])[]): Changes {
  return { entries: entries.map((entry) => [entry].flat()), total: entries.length };
}

describe('pushPaths', () => {
  it('reads the paths of the push trigger and nothing else', () => {
    const text = [
      'name: demo',
      'on:',
      '  push:',
      '    branches: [main]',
      '    paths:',
      "      - 'core/**' # the CLI",
      '# a comment at column zero',
      '      - "shared/**"',
      '      - package.json',
      '  pull_request:',
      '    paths:',
      "      - 'docs/**'",
      'jobs: {}',
    ].join('\n');

    expect(pushPaths(text)).toEqual(['core/**', 'shared/**', 'package.json']);
  });

  it('returns no paths when the push trigger has none', () => {
    expect(pushPaths('on:\n  push:\n    branches: [main]\n  workflow_dispatch:\n')).toEqual([]);
    expect(pushPaths('on:\n  workflow_dispatch:\n')).toEqual([]);
  });

  it.each(workflows.map(({ name }) => name))('agrees with the YAML parser on %s', (name) => {
    const { text, parsed } = workflowNamed(name);

    expect(pushPaths(text)).toEqual(fieldAt(parsed, 'on', 'push', 'paths') ?? []);
  });
});

describe('matchesPaths', () => {
  it.each([
    ['core/cli.mjs', true],
    ['core/diff/git/patches.mjs', true],
    ['languages/java/adapters/java-runner.mjs', true],
    ['package.json', true],
    ['.github/workflows/java-e2e.yml', true],
    ['languages/javascript/index.mjs', false],
    ['languages/python/rules/rules.mjs', false],
    ['docs/usage.md', false],
    ['packages/package.json', false],
    ['.github/workflows/go-e2e.yml', false],
  ])('%s matches: %s', (file, expected) => {
    expect(matchesPaths(file, PATTERNS)).toBe(expected);
  });

  it('treats * as one path segment, ? as one character, **/ as any number of folders', () => {
    expect(matchesPaths('docs/a.md', ['docs/*.md'])).toBe(true);
    expect(matchesPaths('docs/deep/a.md', ['docs/*.md'])).toBe(false);
    expect(matchesPaths('a/b1.txt', ['a/b?.txt'])).toBe(true);
    expect(matchesPaths('src/pom.xml', ['**/pom.xml'])).toBe(true);
    expect(matchesPaths('pom.xml', ['**/pom.xml'])).toBe(true);
    expect(matchesPaths('a/x/y/b', ['a/**/b'])).toBe(true);
    expect(matchesPaths('a/b', ['a/**/b'])).toBe(true);
  });

  it('lets a later negated pattern exclude a file and a later pattern include it again', () => {
    expect(matchesPaths('core/a.md', ['core/**', '!core/*.md'])).toBe(false);
    expect(matchesPaths('core/a.md', ['core/**', '!core/*.md', 'core/a.md'])).toBe(true);
  });
});

describe('selectJobs', () => {
  it.each(['push', 'workflow_dispatch'])('runs everything on a %s run', (event) => {
    expect(selectJobs({ event, changes: undefined, patterns: PATTERNS }).run).toBe(true);
  });

  it('runs when a changed file is in the paths and names that file', () => {
    expect(
      selectJobs({
        event: 'pull_request',
        changes: changes('docs/usage.md', 'languages/java/adapters/java-runner.mjs'),
        patterns: PATTERNS,
      }),
    ).toEqual({
      run: true,
      reason: "languages/java/adapters/java-runner.mjs is in the workflow's paths",
    });
  });

  it('skips when no changed file is in the paths', () => {
    const selection = selectJobs({
      event: 'pull_request',
      changes: changes('docs/usage.md', 'languages/python/rules/rules.mjs'),
      patterns: PATTERNS,
    });

    expect(selection).toEqual({
      run: false,
      reason: "none of the 2 changed files is in the workflow's paths, so its jobs are skipped",
    });
  });

  it('runs when a renamed file moved out of the paths', () => {
    const renamed = changes(['docs/java-runner.mjs', 'languages/java/adapters/java-runner.mjs']);

    expect(selectJobs({ event: 'pull_request', changes: renamed, patterns: PATTERNS }).run).toBe(
      true,
    );
  });

  it('runs everything when the files cannot be listed, are listed only in part, or there are no paths', () => {
    const docs = changes('docs/usage.md');
    const partial = { entries: docs.entries, total: 3001 };
    const uncounted = { entries: docs.entries, total: undefined };

    expect(selectJobs({ event: 'pull_request', changes: undefined, patterns: PATTERNS }).run).toBe(
      true,
    );
    expect(selectJobs({ event: 'pull_request', changes: partial, patterns: PATTERNS }).run).toBe(
      true,
    );
    expect(selectJobs({ event: 'pull_request', changes: uncounted, patterns: PATTERNS }).run).toBe(
      true,
    );
    expect(selectJobs({ event: 'pull_request', changes: docs, patterns: [] }).run).toBe(true);
  });
});

describe('selectWorkflowJobs', () => {
  const workflow = '.github/workflows/java-e2e.yml';

  function actionsScript({
    eventName,
    files,
    failure,
  }: {
    readonly eventName: string;
    readonly files?: readonly ChangedFile[];
    readonly failure?: string;
  }): { calls: unknown[][]; script: WorkflowScript } {
    const calls: unknown[][] = [];
    const github = {
      rest: { pulls: { listFiles: 'listFiles' } },
      paginate: (method: unknown, options: Readonly<Record<string, unknown>>) => {
        calls.push(['paginate', method, options]);
        return failure === undefined
          ? Promise.resolve(files ?? [])
          : Promise.reject(new Error(failure));
      },
    };
    const context = {
      eventName,
      repo: { owner: 'owner', repo: 'repo' },
      payload: { pull_request: { number: 7, changed_files: files?.length ?? 0 } },
    };
    const core = {
      notice: (text: string) => {
        calls.push(['notice', text]);
      },
      warning: (text: string) => {
        calls.push(['warning', text]);
      },
      setOutput: (name: string, value: string) => {
        calls.push(['setOutput', name, value]);
      },
    };
    return { calls, script: { github, context, core, workflow: path.join(root, workflow) } };
  }

  const listing = [
    'paginate',
    'listFiles',
    { owner: 'owner', repo: 'repo', pull_number: 7, per_page: 100 },
  ];

  it('skips the jobs of a pull request that changes none of the paths', async () => {
    const { calls, script } = actionsScript({
      eventName: 'pull_request',
      files: [{ filename: 'docs/usage.md' }, { filename: 'languages/go/go.mjs' }],
    });

    expect(await selectWorkflowJobs(script)).toBe(false);
    expect(calls).toEqual([
      listing,
      [
        'notice',
        `${script.workflow}: none of the 2 changed files is in the workflow's paths, so its jobs are skipped.`,
      ],
      ['setOutput', 'run', 'false'],
    ]);
  });

  it('runs the jobs when a file moved out of the paths', async () => {
    const { calls, script } = actionsScript({
      eventName: 'pull_request',
      files: [{ filename: 'docs/old.mjs', previous_filename: 'languages/java/old.mjs' }],
    });

    expect(await selectWorkflowJobs(script)).toBe(true);
    expect(calls.at(-1)).toEqual(['setOutput', 'run', 'true']);
  });

  it('runs the jobs with a warning when the files cannot be listed', async () => {
    const { calls, script } = actionsScript({ eventName: 'pull_request', failure: 'rate limited' });

    expect(await selectWorkflowJobs(script)).toBe(true);
    expect(calls.slice(1)).toEqual([
      ['warning', "Listing the pull request's files failed: rate limited"],
      ['notice', `${script.workflow}: the changed files could not be listed, so everything runs.`],
      ['setOutput', 'run', 'true'],
    ]);
  });

  it('runs the jobs of a push without listing files', async () => {
    const { calls, script } = actionsScript({ eventName: 'push' });

    expect(await selectWorkflowJobs(script)).toBe(true);
    expect(calls).toEqual([
      ['notice', `${script.workflow}: a push run checks everything.`],
      ['setOutput', 'run', 'true'],
    ]);
  });
});

const SUITE_SHARDS: Readonly<Record<string, { suite: string; shards: number }>> = {
  'typescript.yml': { suite: 'unit', shards: 3 },
  'java-e2e.yml': { suite: 'java', shards: 4 },
  'kotlin-e2e.yml': { suite: 'kotlin', shards: 3 },
  'python-e2e.yml': { suite: 'python', shards: 2 },
  'go-e2e.yml': { suite: 'go', shards: 1 },
};

function selectionStep(name: string): string {
  const suite = SUITE_SHARDS[name];
  const extra =
    suite === undefined ? '' : `, suite: '${suite.suite}', shards: ${String(suite.shards)}`;
  return [
    'const { selectWorkflowJobs } = await import(`${process.env.GITHUB_WORKSPACE}/scripts/ci/affected-jobs.mts`);',
    `await selectWorkflowJobs({ github, context, core, workflow: '.github/workflows/${name}'${extra} });`,
    '',
  ].join('\n');
}

function ungatedJobs(parsed: unknown): string[] {
  return Object.entries(fieldsOf(fieldAt(parsed, 'jobs')) ?? {})
    .filter(([job]) => job !== 'changes')
    .filter(
      ([, definition]) =>
        ![fieldAt(definition, 'needs')].flat().includes('changes') ||
        (!String(fieldAt(definition, 'if')).includes('always()') &&
          fieldAt(definition, 'if') !== "needs.changes.outputs.run == 'true'"),
    )
    .map(([job]) => job);
}

describe('workflows that select their jobs from the changed files', () => {
  it('are every workflow that runs on the run-ci label', () => {
    const labeled = workflows
      .filter(({ parsed }) =>
        listOf(fieldAt(parsed, 'on', 'pull_request', 'types')).includes('labeled'),
      )
      .map(({ name }) => name);

    expect(selecting.map(({ name }) => name)).toEqual(labeled);
  });

  const pathSelecting = selecting.filter(({ name }) => SUITE_SHARDS[name] === undefined);

  it.each(selecting.map(({ name }) => name))(
    '%s: selects with the script of the selection',
    (name) => {
      expect(
        fieldAt(workflowNamed(name).parsed, 'jobs', 'changes', 'steps', -1, 'with', 'script'),
      ).toBe(selectionStep(name));
    },
  );

  it.each(pathSelecting.map(({ name }) => name))(
    '%s: lists its own file and the selection in its paths',
    (name) => {
      const { parsed } = workflowNamed(name);
      const own: unknown[] = ['scripts/ci/**', `.github/workflows/${name}`];

      expect(
        listOf(fieldAt(parsed, 'on', 'push', 'paths')).filter((pattern) => own.includes(pattern)),
      ).toEqual(own);
    },
  );

  it.each(pathSelecting.map(({ name }) => name))('%s: gates every job on the selection', (name) => {
    const { parsed } = workflowNamed(name);

    expect(ungatedJobs(parsed)).toEqual([]);
  });

  it.each(selecting.map(({ name }) => name))(
    '%s: selects on the run-ci label with read-only access to the pull request',
    (name) => {
      const changes = fieldAt(workflowNamed(name).parsed, 'jobs', 'changes');

      expect([
        fieldAt(changes, 'if'),
        fieldAt(changes, 'permissions'),
        fieldAt(changes, 'steps', 0, 'with'),
      ]).toEqual([
        "github.event_name != 'pull_request' || contains(github.event.pull_request.labels.*.name, 'run-ci')",
        { contents: 'read', 'pull-requests': 'read' },
        SUITE_SHARDS[name] === undefined
          ? { 'sparse-checkout': '.github/workflows\nscripts/ci\n' }
          : { 'fetch-depth': 0 },
      ]);
    },
  );

  const suiteWorkflows = selecting.filter(
    ({ name }) => name !== 'typescript.yml' && SUITE_SHARDS[name] !== undefined,
  );

  it.each(suiteWorkflows.map(({ name }) => name))(
    '%s: runs the steps of a shard only when the selection has files for it, and writes the selection for the runner',
    (name) => {
      const language = name.replace('-e2e.yml', '');
      const shard = fieldAt(workflowNamed(name).parsed, 'jobs', `${language}-shard`);
      const steps = listOf(fieldAt(shard, 'steps'));

      expect(fieldAt(shard, 'env', 'SHARD_RUNS')).toBe(
        '${{ contains(fromJSON(needs.changes.outputs.shards), matrix.shard) }}',
      );
      expect(
        steps.filter((step) => !String(fieldAt(step, 'if')).includes("env.SHARD_RUNS == 'true'")),
      ).toEqual([]);
      expect(
        steps.some((step) => String(fieldAt(step, 'run')).includes('NITPICKER_TEST_SELECTION=')),
      ).toBe(true);
    },
  );

  it.each(suiteWorkflows.map(({ name }) => name))(
    '%s: hands the selection to the shard plan check',
    (name) => {
      const language = name.replace('-e2e.yml', '');
      const runs = listOf(
        fieldAt(workflowNamed(name).parsed, 'jobs', `${language}-shard-plan`, 'steps'),
      ).map((step) => String(fieldAt(step, 'run')));

      expect(
        runs.some((run) => run.includes(`verify-e2e-shards.mts ${language} --selection`)),
      ).toBe(true);
    },
  );
});

describe('the required checks of the typescript workflow', () => {
  const jobs = fieldAt(workflowNamed('typescript.yml').parsed, 'jobs');

  it('run on every label of a pull request, so a newer run never hides a failure behind a skip', () => {
    expect([
      fieldAt(jobs, 'test', 'if'),
      fieldAt(jobs, 'self-gate', 'if'),
      fieldAt(jobs, 'self-gate-shard', 'if'),
      fieldAt(jobs, 'test-shard', 'if'),
    ]).toEqual([
      'always()',
      "always() && github.ref != 'refs/heads/main'",
      "github.ref != 'refs/heads/main'",
      "github.event_name != 'pull_request' || contains(github.event.pull_request.labels.*.name, 'run-ci')",
    ]);
    expect(fieldAt(jobs, 'test', 'steps', 0, 'run')).toBe(
      [
        'if [ "$CHANGES" = skipped ]; then',
        '  echo "::error::The tests did not run: add the run-ci label to run CI on this pull request."',
        'fi',
        'test "$CHANGES" = success',
        'if [ "$SHARDS" = \'[]\' ]; then exit 0; fi',
        'test "$RESULT" = success',
        '',
      ].join('\n'),
    );
  });

  it('combines the reports of every self-gate shard on the commit the shards compared', () => {
    const runsOf = (job: string): string[] =>
      listOf(fieldAt(jobs, job, 'steps')).map((step) => String(fieldAt(step, 'run')));
    const budgetOf = (job: string): string[] =>
      (
        runsOf(job).find((run) =>
          run.includes("commit --quiet --no-verify -m 'CI time budgets'"),
        ) ?? ''
      )
        .trimEnd()
        .split('\n');
    const shards = listOf(fieldAt(jobs, 'self-gate-shard', 'strategy', 'matrix', 'shard'));
    const combining = budgetOf('self-gate');

    expect(fieldAt(jobs, 'self-gate', 'needs')).toEqual(['self-gate-shard', 'self-gate-tests']);
    expect(shards).toEqual([1, 2, 3]);
    expect(
      runsOf('self-gate').filter((run) => run.startsWith('node core/cli.mts aggregate')),
    ).toEqual([
      [
        'node core/cli.mts aggregate --input-root reports/shards',
        `--shard-count ${String(shards.length)} --output reports/nitpicker`,
      ].join(' '),
    ]);
    expect(combining.slice(-2)).toEqual([
      'checkout_date="$(git show --no-patch --format=%cI HEAD)"',
      [
        'GIT_AUTHOR_DATE="$checkout_date" GIT_COMMITTER_DATE="$checkout_date"',
        'git -c user.name=nitpicker -c user.email=nitpicker@users.noreply.github.com',
        "commit --quiet --no-verify -m 'CI time budgets' -- nitpicker.config.json",
      ].join(' '),
    ]);
    expect(budgetOf('self-gate-shard').slice(0, combining.length)).toEqual(combining);
    expect(runsOf('self-gate-shard').filter((run) => run.includes('--defer-exit'))).toEqual([]);
  });

  it('runs coverage and CRAP once, on the results the test shards recorded', () => {
    const runsOf = (job: string): string[] =>
      listOf(fieldAt(jobs, job, 'steps')).map((step) => String(fieldAt(step, 'run')));
    const gateStep = listOf(fieldAt(jobs, 'self-gate-tests', 'steps')).find((step) =>
      String(fieldAt(step, 'run')).startsWith('node core/cli.mts'),
    );

    expect({
      needs: fieldAt(jobs, 'self-gate-tests', 'needs'),
      shardRecords: runsOf('test-shard').some((run) =>
        run.includes('--reporter=blob --outputFile'),
      ),
      shardsSkip: runsOf('self-gate-shard').some((run) =>
        run.includes(
          "config.disable = [...new Set([...(config.disable ?? []), 'coverage', 'crap'])]",
        ),
      ),
      gate: fieldAt(gateStep, 'run'),
      results: fieldAt(gateStep, 'env', 'NITPICKER_TEST_RESULTS'),
    }).toEqual({
      needs: ['changes', 'test-shard'],
      shardRecords: true,
      shardsSkip: true,
      gate: 'node core/cli.mts --analyzer coverage --analyzer crap --output reports/self-gate-tests',
      results: 'reports/test-results',
    });
  });

  it('lets no workflow that runs on a label look at which label was added', () => {
    const labeled = workflows.filter(({ parsed }) =>
      listOf(fieldAt(parsed, 'on', 'pull_request', 'types')).includes('labeled'),
    );

    expect(labeled.filter(({ text }) => text.includes('github.event.label.name'))).toEqual([]);
  });
});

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
    'languages/x/y.e2e.test.mts': "const on = process.env.NITPICKER_JAVA_E2E === '1';",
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
    expect(pick({})).toMatchObject({ run: true, files: ['core/a.test.mts'], shards: [1] });
  });

  it('skips a suite that the change cannot affect', () => {
    expect(pick({ suite: 'java' })).toMatchObject({ run: false, files: [], shards: [] });
  });

  it('selects the end-to-end files of the suite', () => {
    expect(
      pick({ suite: 'java', changed: ['languages/x/y.e2e.test.mts'], shardCount: 2 }),
    ).toMatchObject({
      run: true,
      files: ['languages/x/y.e2e.test.mts'],
      shards: [1],
    });
  });

  it.each([
    ['a push', { event: 'push' }],
    ['a run-all-ci label', { labels: ['run-ci', 'run-all-ci'] }],
    ['files that could not be listed', { changes: undefined }],
    ['an incomplete listing', { changes: { entries: [['core/a.mts']], total: 5 } }],
    ['a path that configures every test', { changed: ['package.json'] }],
  ])('runs every test and every shard for %s', (_name, override) => {
    expect(pick(override)).toMatchObject({ run: true, files: undefined, shards: [1, 2, 3] });
  });
});
