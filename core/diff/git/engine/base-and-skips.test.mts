import { rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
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
import { askEngine, engine, thrownMessage } from './engine-command.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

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

const GROUP = 5;
const PATH_GROUPS = Array.from({ length: Math.ceil(PATHS.length / GROUP) }, (_, index) =>
  PATHS.slice(index * GROUP, (index + 1) * GROUP),
);

const KEY = ['-----BEGIN RSA ', 'PRIVATE KEY-----'].join('');

function engineAnswer(request: object): unknown {
  return askEngine('git-changes', temporaryRoot('nitpicker-request-'), request);
}

function compareBase(
  root: string,
  given: {
    readonly explicitBase?: string;
    readonly configuredBase?: string;
    readonly environment?: Record<string, string>;
    readonly staged?: boolean;
  },
): { readonly engine: unknown; readonly ts: unknown } {
  const request = { ...given, repositoryRoot: root, staged: given.staged ?? false };
  const asked = {
    root,
    base: given.explicitBase,
    configuredBase: given.configuredBase,
    environment: given.environment,
    staged: request.staged,
  };
  const message = thrownMessage(() => resolveComparison(root, resolveBase(request).baseRef));
  if (message === '') {
    return { engine: fieldOf(engineAnswer(asked), 'base'), ts: resolveBase(request) };
  }
  return { engine: thrownMessage(() => engineAnswer(asked)).includes(message), ts: true };
}

function branch(root: string, name: string, file: string): void {
  fixtureGit(root, ['checkout', '-q', '-b', name]);
  writeFiles(root, { [file]: `${name}\n` });
  commit(root, name);
}

function track(root: string, name: string, at: string): void {
  fixtureGit(root, ['update-ref', `refs/remotes/${name}`, at]);
}

const STEPS: readonly ((root: string, baseSha: string) => void)[] = [
  (root) => {
    writeFiles(root, { 'a.txt': 'edited\n' });
  },
  (root) => {
    branch(root, 'work', 'b.txt');
  },
  (root) => {
    fixtureGit(root, ['remote', 'add', 'fork', root]);
  },
  (root, baseSha) => {
    fixtureGit(root, ['remote', 'add', 'origin', root]);
    track(root, 'origin/main', baseSha);
  },
  (root) => {
    track(root, 'origin/integration', 'HEAD');
    branch(root, 'topic', 'c.txt');
  },
  (root) => {
    fixtureGit(root, ['branch', '-q', '--set-upstream-to=work']);
  },
  (root) => {
    fixtureGit(root, ['remote', 'add', 'upstream', root]);
    track(root, 'upstream/main', 'HEAD');
    fixtureGit(root, ['symbolic-ref', 'refs/remotes/upstream/HEAD', 'refs/remotes/upstream/main']);
  },
];

function variants(baseSha: string): Parameters<typeof compareBase>[1][] {
  return [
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
}

describe.skipIf(engine === undefined)('the base the engine chooses', () => {
  it.each(STEPS.map((_step, index) => index))(
    'is the one the TypeScript chooses, or fails with its message, after step %i',
    (last) => {
      const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
      for (const step of STEPS.slice(0, last + 1)) {
        step(root, baseSha);
      }

      const compared = variants(baseSha).map((variant) => compareBase(root, variant));

      expect(compared.map((one) => one.engine)).toEqual(compared.map((one) => one.ts));
    },
  );

  it('has the same message without a commit', () => {
    const root = temporaryRoot('nitpicker-empty-');
    fixtureGit(root, ['init', '-q']);

    const compared = [{}, { staged: true }].map((given) => compareBase(root, given));

    expect(compared.map((one) => one.engine)).toEqual(compared.map((one) => one.ts));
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
  return { engine: fieldOf(answer, 'skipPlan'), ts };
}

describe.skipIf(engine === undefined)('the analyzers the engine skips', () => {
  it.each(PATH_GROUPS)('are the ones the TypeScript skips when one of %j changes', (...paths) => {
    const before = Object.fromEntries(paths.map((file) => [file, `${file}\n`]));
    const { root, baseSha } = createGitRepository(before);

    const compared = paths.map((file) => {
      writeFiles(root, { [file]: 'changed\n' });
      const plans = skipPlans(root, baseSha);
      fixtureGit(root, ['checkout', '-q', '--', file]);
      return plans;
    });

    expect(compared.map((plans) => plans.engine)).toEqual(compared.map((plans) => plans.ts));
  });

  it('reads an edited text file that is large or holds a key, and any added or removed one', () => {
    const { root, baseSha } = createGitRepository({ 'a.md': 'a\n', 'b.md': KEY, 'c.md': 'c\n' });
    const edits: (() => void)[] = [
      () => {
        writeFiles(root, { 'a.md': 'edited\n' });
      },
      () => {
        writeFiles(root, { 'a.md': KEY });
      },
      () => {
        writeFiles(root, { 'b.md': 'key removed\n' });
      },
      () => {
        writeFiles(root, { 'a.md': 'x'.repeat(1024 * 1024 + 1) });
      },
      () => {
        writeFiles(root, { 'new.md': 'new\n' });
      },
      () => {
        rmSync(path.join(root, 'c.md'));
      },
    ];

    const compared = edits.map((edit) => {
      edit();
      const plans = skipPlans(root, baseSha);
      fixtureGit(root, ['checkout', '-q', '--', '.']);
      fixtureGit(root, ['clean', '-qfd']);
      return plans;
    });

    expect(compared.map((plans) => plans.engine)).toEqual(compared.map((plans) => plans.ts));
  });
});
