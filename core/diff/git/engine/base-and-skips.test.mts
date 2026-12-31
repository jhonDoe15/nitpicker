import { execFileSync } from 'node:child_process';
import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  EVERYTHING_INPUTS,
  EXECUTION_INPUTS,
  REPOSITORY_INPUTS,
  sourceInputs,
} from '../../../../shared/input-sets/inputs.mts';
import { planSnapshotSkips } from '../../skipping/plan.mts';
import { resolveBase } from '../repository/base-ref.mts';
import { captureWorkingTree, resolveComparison } from '../repository/git.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const engine = findEngine(engineEnvironment());

const ANALYZERS = [
  { name: 'everything', inputs: EVERYTHING_INPUTS },
  { name: 'repository', inputs: REPOSITORY_INPUTS },
  { name: 'execution', inputs: EXECUTION_INPUTS },
  { name: 'typescript', inputs: sourceInputs(['ts']) },
  { name: 'java', inputs: sourceInputs(['java']), dependencies: ['compile', 'unknown'] },
  { name: 'compile', inputs: sourceInputs(['gradle']), colocatedWith: ['classes'] },
  { name: 'classes', inputs: sourceInputs(['class']) },
  { name: 'custom', inputs: sourceInputs(['none']), custom: true },
  { name: 'undeclared' },
];

const PATHS = [
  'README.md',
  'README',
  'license.TXT',
  'docs/guide.markdown',
  'docs/logo.png',
  'src/notes.md',
  'modules/api/notes.md',
  'config/rules.md',
  'app/config/rules.md',
  'gradle/libs.versions.toml',
  'app/build.gradle.kts',
  '.mvn/notes.md',
  'nitpicker.config.json',
  'tsconfig.build.json',
  '.eslintrc',
  'vitest.config.mts',
  '.env',
  'Makefile',
  'tool.sh',
  'Main.java',
  'view.ts',
  'data.json',
  'noextension',
  'package-lock.json',
  'npm-shrinkwrap.json',
  'pnpm-workspace.yaml',
  '.yarnrc.yml',
  'pyproject.toml',
  '.ruff.toml',
  'requirements-dev.txt',
  'poetry.lock',
  'go.work.sum',
  '.golangci.yml',
  'mvnw.cmd',
  'justfile',
  '.prettierignore',
  'knip.json',
  '.c8rc.json',
  'detekt-config.yml',
  'public/logo.webp',
  '__mocks__/notes.md',
  'docs/CHANGELOG.rst',
];

const KEY = ['-----BEGIN RSA ', 'PRIVATE KEY-----'].join('');

type Answer = {
  readonly base: unknown;
  readonly skipPlan?: unknown;
};

function engineAnswer(request: object): Answer {
  const requestFile = path.join(temporaryRoot('nitpicker-request-'), 'request.json');
  writeFileSync(requestFile, JSON.stringify(request));
  const output = execFileSync(engine ?? '', ['git-changes', '--request', requestFile], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return JSON.parse(output) as Answer;
}

function thrown(action: () => unknown): string {
  try {
    action();
  } catch (error) {
    return (error as Error).message;
  }
  return '';
}

function compareBase(
  root: string,
  given: {
    readonly explicitBase?: string;
    readonly configuredBase?: string;
    readonly environment?: Record<string, string>;
    readonly staged?: boolean;
  },
): void {
  const request = { ...given, repositoryRoot: root, staged: given.staged ?? false };
  const asked = {
    root,
    base: given.explicitBase,
    configuredBase: given.configuredBase,
    environment: given.environment,
    staged: request.staged,
  };
  const message = thrown(() => resolveComparison(root, resolveBase(request).baseRef));
  if (message === '') {
    expect(engineAnswer(asked).base).toEqual(resolveBase(request));
  } else {
    expect(() => engineAnswer(asked)).toThrow(message);
  }
}

function branch(root: string, name: string, file: string): void {
  fixtureGit(root, ['checkout', '-q', '-b', name]);
  writeFiles(root, { [file]: `${name}\n` });
  commit(root, name);
}

function track(root: string, name: string, at: string): void {
  fixtureGit(root, ['update-ref', `refs/remotes/${name}`, at]);
}

describe.skipIf(engine === undefined)('the base the engine chooses', () => {
  it('is the one the TypeScript chooses, or fails with its message', () => {
    const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
    const variants = [
      {},
      { staged: true },
      { explicitBase: baseSha },
      { explicitBase: 'missing' },
      { environment: { GITHUB_BASE_REF: 'main' } },
      { environment: { CHANGE_TARGET: '', CI_MERGE_REQUEST_TARGET_BRANCH_NAME: 'refs/heads/x' } },
      { configuredBase: 'main' },
      { configuredBase: 'HEAD' },
      { configuredBase: baseSha },
      { configuredBase: 'work' },
    ];
    const compareAll = (): void => {
      for (const variant of variants) {
        compareBase(root, variant);
      }
    };

    compareAll();
    branch(root, 'work', 'b.txt');
    compareAll();
    fixtureGit(root, ['remote', 'add', 'fork', root]);
    compareAll();
    fixtureGit(root, ['remote', 'add', 'origin', root]);
    track(root, 'origin/main', baseSha);
    compareAll();
    track(root, 'origin/integration', 'HEAD');
    branch(root, 'topic', 'c.txt');
    compareAll();
    fixtureGit(root, ['branch', '-q', '--set-upstream-to=work']);
    compareAll();
    fixtureGit(root, ['remote', 'add', 'upstream', root]);
    track(root, 'upstream/main', 'HEAD');
    fixtureGit(root, ['symbolic-ref', 'refs/remotes/upstream/HEAD', 'refs/remotes/upstream/main']);
    compareAll();
  }, 60_000);

  it('has the same message without a commit', () => {
    const root = temporaryRoot('nitpicker-empty-');
    fixtureGit(root, ['init', '-q']);

    compareBase(root, {});
    compareBase(root, { staged: true });
  });
});

function skipPlans(
  root: string,
  baseSha: string,
): { readonly engine: unknown; readonly ts: unknown } {
  const comparison = resolveComparison(root, baseSha);
  const headSha = captureWorkingTree(root, comparison.headSha);
  const roots = ['modules/api'];
  const answer = engineAnswer({
    root,
    base: baseSha,
    capture: true,
    skips: { analyzers: ANALYZERS, roots },
  });
  const ts = planSnapshotSkips({
    repositoryRoot: root,
    mergeBaseSha: comparison.mergeBaseSha,
    headSha,
    analyzers: ANALYZERS,
    roots,
  });
  return { engine: answer.skipPlan, ts };
}

describe.skipIf(engine === undefined)('the analyzers the engine skips', () => {
  it('are the ones the TypeScript skips, for each kind of path and change', () => {
    const before = Object.fromEntries(PATHS.map((file) => [file, `${file}\n`]));
    const { root, baseSha } = createGitRepository(before);
    for (const file of PATHS) {
      writeFiles(root, { [file]: 'changed\n' });
      const plans = skipPlans(root, baseSha);
      expect([file, plans.engine]).toEqual([file, plans.ts]);
      fixtureGit(root, ['checkout', '-q', '--', file]);
    }
  }, 60_000);

  it('reads an edited text file that is large or holds a key, and any added or removed one', () => {
    const { root, baseSha } = createGitRepository({ 'a.md': 'a\n', 'b.md': KEY, 'c.md': 'c\n' });
    const edits: (() => void)[] = [
      () => writeFiles(root, { 'a.md': 'edited\n' }),
      () => writeFiles(root, { 'a.md': KEY }),
      () => writeFiles(root, { 'b.md': 'key removed\n' }),
      () => writeFiles(root, { 'a.md': 'x'.repeat(1024 * 1024 + 1) }),
      () => writeFiles(root, { 'new.md': 'new\n' }),
      () => rmSync(path.join(root, 'c.md')),
    ];
    for (const [index, edit] of edits.entries()) {
      edit();
      const plans = skipPlans(root, baseSha);
      expect([index, plans.engine]).toEqual([index, plans.ts]);
      fixtureGit(root, ['checkout', '-q', '--', '.']);
      fixtureGit(root, ['clean', '-qfd']);
    }
  });
});
