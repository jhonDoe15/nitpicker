import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readdirSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { byText } from '../../../../shared/text-order/by-text.mts';
import { seedMutantsFromBase } from './python-mutation-reuse.mts';
import { createToolContext } from '../python-tools.mts';
import type { Launcher } from '../typed/environment/launcher-types.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { environmentWithoutGit } from '../../../../shared/test-support/environment/git-free-environment.mts';

const roots: string[] = [];

type Files = Readonly<Record<string, string>>;

const templates = new Map<string, string>();
const environment = {
  ...environmentWithoutGit(),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};

function git(cwd: string, ...arguments_: string[]): string {
  return execFileSync('git', arguments_, {
    cwd,
    encoding: 'utf8',
    env: environment,
    timeout: 60_000,
  }).trim();
}

function temporaryRoot(): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-python-reuse-')));
  roots.push(root);
  return root;
}

const BASE_FILES = {
  'src/a.py': 'def f():\n    return 1\n',
  'src/pkg/b.py': 'def g():\n    return 1\n',
  'src/pkg/c.py': 'from . import b\n\n\ndef h():\n    return b.g()\n',
  'src/helper.py': 'def f(x):\n    return x + 2\n',
  'src/core.py': 'from helper import f\n\n\ndef g(x):\n    return 1 if f(x) > 3 else 0\n',
  'src/top.py': 'import core\n\n\ndef run():\n    return core.g(1)\n',
  'tests/test_a.py': 'def test_f():\n    pass\n',
  'uv.lock': 'lock\n',
  'manage.py': '',
  'pytest.ini': '[pytest]\npython_files = check_*.py test_*.py\n',
};

function inProject(prefix: string, files: Files): Record<string, string> {
  return Object.fromEntries(Object.entries(files).map(([file, text]) => [prefix + file, text]));
}

beforeAll(() => {
  for (const prefix of ['', 'proj/']) {
    const root = temporaryRoot();
    git(root, 'init', '-q', '-b', 'main');
    git(root, 'config', 'user.name', 'Reuse Test');
    git(root, 'config', 'user.email', 'reuse@example.invalid');
    writeFiles(root, { ...inProject(prefix, BASE_FILES), 'README.md': 'readme\n' });
    git(root, 'add', '-A');
    git(root, 'commit', '-q', '-m', 'base');
    templates.set(prefix, root);
  }
});

afterAll(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function scenario({
  prefix = '',
  changes,
  rootChanges = {},
  removed = [],
  baseMutants = true,
}: {
  readonly prefix?: string;
  readonly changes: Files;
  readonly rootChanges?: Files;
  readonly removed?: readonly string[];
  readonly baseMutants?: boolean;
}) {
  const head = temporaryRoot();
  const base = temporaryRoot();
  cpSync(templates.get(prefix) ?? '', head, { recursive: true });
  cpSync(templates.get(prefix) ?? '', base, { recursive: true });
  writeFiles(head, { ...inProject(prefix, changes), ...rootChanges });
  for (const file of removed) {
    rmSync(path.join(head, prefix + file));
  }
  git(head, 'add', '-A');
  git(head, 'commit', '-q', '--allow-empty', '-m', 'head');
  const baselineRoot = path.join(base, prefix);
  if (baseMutants) {
    writeFiles(baselineRoot, {
      'mutants/src/a.py.meta': '{"exit_code_by_key": {"a.x_f__mutmut_1": 0}}',
      'mutants/src/pkg/b.py.meta': '{"exit_code_by_key": {}}',
      'mutants/src/pkg/c.py.meta': '{"exit_code_by_key": {}}',
      'mutants/src/helper.py.meta': '{"exit_code_by_key": {}}',
      'mutants/src/core.py.meta': '{"exit_code_by_key": {}}',
      'mutants/src/top.py.meta': '{"exit_code_by_key": {}}',
      'mutants/src/a.py': 'generated',
      'mutants/mutmut-stats.json': '{}',
      'mutants/tests/test_a.py': 'copied test',
    });
  }
  return { baselineRoot, projectRoot: path.join(head, prefix) };
}

const launcherOf = (command: string): Launcher => ({
  description: 'the test',
  launch: (_tool: string, args: readonly string[]) => ({ command, args, env: {} }),
});
const launcher = launcherOf('python3');

type Setup = { readonly baselineRoot: string; readonly projectRoot: string };
type Overrides = {
  readonly launcher?: Launcher;
  readonly sourceRoots?: string[];
  readonly snapshot?: string;
  readonly baselineRoot?: string | undefined;
  readonly projectRoot?: string;
  readonly env?: Record<string, string>;
};

function seed(setup: Setup, overrides: Overrides = {}) {
  const { launcher: chosen = launcher, sourceRoots = ['src'], env = {}, ...rest } = overrides;
  const roots = { ...setup, ...rest };
  return seedMutantsFromBase({
    ...createToolContext({
      projectRoot: roots.projectRoot,
      liveRoot: roots.projectRoot,
      baselineRoot: roots.baselineRoot,
      snapshot: roots.snapshot ?? 'head',
      reportRoot: temporaryRoot(),
      settings: { sourceRoots, environment: 'path' },
    }),
    launcher: chosen,
    env,
  });
}

function seeded(projectRoot: string): string[] {
  const directory = path.join(projectRoot, 'mutants');
  return existsSync(directory)
    ? readdirSync(directory, { recursive: true, encoding: 'utf8' }).sort(byText)
    : [];
}

const MODULES = ['a', 'core', 'helper', 'pkg/b', 'pkg/c', 'top'];

function resultsOf(modules: readonly string[]): string[] {
  const directories = modules.some((name) => name.startsWith('pkg/')) ? ['src/pkg'] : [];
  return [
    'src',
    ...directories,
    ...modules.map((name) => path.join('src', `${name}.py.meta`)),
  ].sort(byText);
}

const ALL_RESULTS = resultsOf(MODULES);
const RESULTS_EXCEPT_A = resultsOf(MODULES.filter((name) => name !== 'a'));

describe('reusing the base mutation results on head', () => {
  it('copies only the result files of the base when just mutated sources changed', () => {
    const setup = scenario({
      changes: { 'src/a.py': 'def f():\n    return 2\n', 'src/new.py': 'x = 1\n' },
    });

    expect(seed(setup)).toBe(true);

    expect(seeded(setup.projectRoot)).toEqual(RESULTS_EXCEPT_A);
  });

  it('reuses the results when nothing changed', () => {
    const setup = scenario({ changes: {} });

    expect(seed(setup)).toBe(true);
    expect(seeded(setup.projectRoot)).toEqual(ALL_RESULTS);
  });

  it('works in a project below the repository root', () => {
    const setup = scenario({
      prefix: 'proj/',
      changes: { 'src/a.py': 'def f():\n    return 2\n' },
    });

    expect(seed(setup)).toBe(true);
    expect(seeded(setup.projectRoot)).toEqual(RESULTS_EXCEPT_A);
  });

  it('runs every mutant when the change reaches outside the project', () => {
    const setup = scenario({
      prefix: 'proj/',
      changes: { 'src/a.py': 'def f():\n    return 2\n' },
      rootChanges: { 'README.md': 'changed\n' },
    });

    expect(seed(setup)).toBe(false);
  });

  it.each([
    ['a test', { 'tests/test_a.py': 'def test_f():\n    assert True\n' }],
    ['a test module next to the sources', { 'src/pkg/test_b.py': 'x = 1\n' }],
    ['a test module named like *_test.py', { 'src/pkg/b_test.py': 'x = 1\n' }],
    ['a conftest', { 'src/conftest.py': 'x = 1\n' }],
    ['the tests.py of a Django app', { 'src/polls/tests.py': 'x = 1\n' }],
    ['a tests directory inside the sources', { 'src/pkg/tests/helper.py': 'x = 1\n' }],
    ['a file the pytest python_files names', { 'src/pkg/check_b.py': 'x = 1\n' }],
    ['a dependency lock', { 'uv.lock': 'new lock\n' }],
    ['a source the module listing leaves out', { 'src/venv/tool.py': 'x = 1\n' }],
    ['a file outside the source roots', { 'scripts/run.py': 'x = 1\n' }],
    ['a file that is not Python', { 'src/data.json': '{}\n' }],
    ['a source and a test together', { 'src/a.py': 'x = 1\n', 'tests/test_a.py': 'y = 1\n' }],
  ])('runs every mutant when %s changed', (_, changes) => {
    const setup = scenario({ changes });

    expect(seed(setup)).toBe(false);
    expect(seeded(setup.projectRoot)).toEqual([]);
  });

  it('runs every mutant when a source file was deleted or renamed', () => {
    const deleted = scenario({ changes: {}, removed: ['src/pkg/b.py'] });
    const renamed = scenario({
      changes: { 'src/pkg/c.py': 'def g():\n    return 1\n' },
      removed: ['src/pkg/b.py'],
    });

    expect(seed(deleted)).toBe(false);
    expect(seed(renamed)).toBe(false);
  });

  it.each([
    [
      'imports it',
      'src/helper.py',
      'def f(x):\n    return x + 3 if x >= 2 else x + 1\n',
      ['core', 'helper', 'top'],
    ],
    ['imports it through another module', 'src/core.py', 'x = 1\n', ['core', 'top']],
    ['imports it with a relative import', 'src/pkg/b.py', 'x = 1\n', ['pkg/b', 'pkg/c']],
  ])(
    'runs every mutant of a changed module and of the modules that import it (%s)',
    (_, changed, text, stale) => {
      const setup = scenario({ changes: { [changed]: text } });

      expect(seed(setup)).toBe(true);

      expect(seeded(setup.projectRoot)).toEqual(
        resultsOf(MODULES.filter((name) => !stale.includes(name))),
      );
    },
  );

  it('reuses the modules that nothing changed imports, and the ones that import nothing', () => {
    const setup = scenario({ changes: { 'src/top.py': 'x = 1\n' } });

    expect(seed(setup)).toBe(true);

    expect(seeded(setup.projectRoot)).toEqual(resultsOf(MODULES.filter((name) => name !== 'top')));
  });

  it('runs every mutant when the imports cannot be read', () => {
    const setup = scenario({ changes: { 'src/helper.py': 'x = 1\n' } });

    expect(seed(setup, { env: { NITPICKER_ENGINE: 'off' } })).toBe(false);
    expect(seeded(setup.projectRoot)).toEqual([]);
  });

  it('treats a source root of . as all Python files', () => {
    const setup = scenario({ changes: { 'tests/test_a.py': 'x = 1\n', 'src/a.py': 'y = 1\n' } });
    const lenient = scenario({ changes: { 'tools/run.py': 'x = 1\n' } });

    expect(seed(setup, { sourceRoots: ['.'] })).toBe(false);
    expect(seed(lenient, { sourceRoots: ['.'] })).toBe(true);
  });

  it('does nothing on base, without a base directory, or when the base left no results', () => {
    const setup = scenario({ changes: { 'src/a.py': 'x = 1\n' } });
    const without = scenario({ changes: { 'src/a.py': 'x = 1\n' }, baseMutants: false });

    expect(seed(setup, { snapshot: 'base' })).toBe(false);
    expect(seed(setup, { baselineRoot: undefined })).toBe(false);
    expect(seed(without)).toBe(false);
    expect(seeded(without.projectRoot)).toEqual([]);
  });

  it('runs every mutant when git cannot say what changed', () => {
    const setup = scenario({ changes: { 'src/a.py': 'x = 1\n' } });
    const elsewhere = temporaryRoot();
    writeFiles(elsewhere, { 'mutants/src/a.py.meta': '{"exit_code_by_key": {}}' });

    expect(seed(setup, { baselineRoot: elsewhere })).toBe(false);
    expect(seed(setup, { projectRoot: elsewhere })).toBe(false);
  });
});
