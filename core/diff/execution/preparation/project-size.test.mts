import { mkdtempSync, renameSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fixtureGit, useGitFixtures } from '../../git/test-support/git-repository.mts';
import { writeFiles } from '../../git/test-support/fixture-files.mts';
import { prepareTask } from './prepare-task.mts';
import {
  deadlineScaleOf,
  memoizedFileCounter,
  memoryEstimate,
  moduleAllowanceMs,
  projectModuleCount,
  projectFileCount,
  scaledDeadlineMs,
} from './project-size.mts';

function memoryEstimateMegabytes(analyzer: unknown, root: string): number {
  return memoryEstimate(analyzer, root).total;
}

const MINUTE_MS = 60_000;
const SCALE = { perThousandFilesMs: 2 * MINUTE_MS, extensions: ['ts', 'tsx'] };
const STEP = { perThousandFiles: 2 * MINUTE_MS, extensions: ['ts'] };
const git = useGitFixtures();

function gitListedCount(root: string, pathspecs: readonly string[]): number {
  return fixtureGit(root, [
    'ls-files',
    '-z',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    ...pathspecs,
  ])
    .split('\0')
    .filter((file) => file.length > 0).length;
}

function sources(count: number): Record<string, string> {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index) => [`src/m${String(index)}.ts`, '']),
  );
}

function analyzer(extra: object) {
  return {
    name: 'structure',
    version: '1',
    configurationHash: 'hash',
    exclusions: [],
    timeoutMs: 5 * MINUTE_MS,
    timeoutScale: SCALE,
    createInvocation: () => ({ command: 'node', args: [] }),
    ...extra,
  };
}

function contextFor(liveProjectRoot: string) {
  return {
    projectRoot: liveProjectRoot,
    policyRoot: liveProjectRoot,
    toolRoot: liveProjectRoot,
    snapshot: 'head',
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    liveProjectRoot,
    mutationScope: undefined,
    logRoot: undefined,
  };
}

function preparedTimeout(source: object, liveProjectRoot: string): number | undefined {
  const preparation = prepareTask(source, contextFor(liveProjectRoot), undefined);
  return preparation.kind === 'ready' ? preparation.task.timeoutMs : undefined;
}

function preparedAllowance(source: object, liveProjectRoot: string): number | undefined {
  const preparation = prepareTask(source, contextFor(liveProjectRoot), undefined);
  return preparation.kind === 'ready' ? preparation.task.sizeAllowanceMs : undefined;
}

function preparedMemory(source: object, liveProjectRoot: string): number | undefined {
  const preparation = prepareTask(source, contextFor(liveProjectRoot), undefined);
  return preparation.kind === 'ready' ? preparation.task.memoryMegabytes : undefined;
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('analyzer budgets scaled with project size', () => {
  it('adds the per-thousand allowance for each started thousand source files', () => {
    expect(scaledDeadlineMs(5 * MINUTE_MS, STEP, 0)).toBe(5 * MINUTE_MS);
    expect(scaledDeadlineMs(5 * MINUTE_MS, STEP, 1)).toBe(7 * MINUTE_MS);
    expect(scaledDeadlineMs(5 * MINUTE_MS, STEP, 10_000)).toBe(25 * MINUTE_MS);
  });

  it('counts only the listed extensions, tracked or not, outside ignored folders', () => {
    const { root } = git.createGitRepository(
      { ...sources(3), 'src/view.tsx': '', 'README.md': '', '.gitignore': 'dist/\n' },
      { prefix: 'nitpicker-deadline-' },
    );
    writeFiles(root, { 'src/new.ts': '', 'dist/out.ts': '' });

    expect(projectFileCount(root, ['ts', 'tsx'])).toBe(5);
  });

  it('lists a project once per preparation', () => {
    const { root } = git.createGitRepository(sources(2), { prefix: 'nitpicker-deadline-' });
    const countFiles = memoizedFileCounter();

    expect(countFiles(root, ['ts'])).toBe(2);
    writeFiles(root, { 'src/later.ts': '' });
    expect(countFiles(root, ['ts'])).toBe(2);
    expect(memoizedFileCounter()(root, ['ts'])).toBe(3);
  });

  it('gives a scaled analyzer more time on a larger project', () => {
    const { root } = git.createGitRepository(sources(1_001), { prefix: 'nitpicker-deadline-' });

    expect(preparedTimeout(analyzer({}), root)).toBe(9 * MINUTE_MS);
  });

  it('keeps a configured timeout and an unscaled analyzer as they are', () => {
    const { root } = git.createGitRepository(sources(2), { prefix: 'nitpicker-deadline-' });

    expect(preparedTimeout(analyzer({ timeoutMs: MINUTE_MS, configuredTimeout: true }), root)).toBe(
      MINUTE_MS,
    );
    expect(preparedTimeout(analyzer({ timeoutScale: undefined }), root)).toBe(5 * MINUTE_MS);
    expect(deadlineScaleOf({ timeoutScale: { perThousandFilesMs: 0 } })).toBeUndefined();
  });

  it('scales the default deadline of an analyzer that sets neither a timeout nor a scale', () => {
    const { root } = git.createGitRepository(
      { ...sources(1_001), 'README.md': '' },
      { prefix: 'nitpicker-deadline-' },
    );
    const unset = { timeoutMs: undefined, timeoutScale: undefined };
    const memoryScale = { perThousandFilesMegabytes: 100, extensions: ['md'] };

    expect(preparedTimeout(analyzer(unset), root)).toBe(7 * MINUTE_MS);
    expect(preparedTimeout(analyzer({ ...unset, memoryScale }), root)).toBe(6 * MINUTE_MS);
    expect(
      preparedTimeout(analyzer({ ...unset, timeoutMs: MINUTE_MS, configuredTimeout: true }), root),
    ).toBe(MINUTE_MS);
  });

  it('adds a per-module allowance for each build file of the project', () => {
    const { root } = git.createGitRepository(
      {
        ...sources(2),
        'build.gradle': '',
        'app/build.gradle.kts': '',
        'libs/core/pom.xml': '',
        'docs/build.gradle.md': '',
      },
      { prefix: 'nitpicker-deadline-' },
    );
    const moduleFiles = ['build.gradle', 'build.gradle.kts', 'pom.xml'];
    const timeoutScale = { ...SCALE, perModuleMs: MINUTE_MS, moduleFiles };

    expect(projectModuleCount(root, moduleFiles)).toBe(3);
    expect(moduleAllowanceMs({ timeoutScale }, root)).toBe(3 * MINUTE_MS);
    expect(moduleAllowanceMs({ timeoutScale: SCALE }, root)).toBe(0);
    expect(preparedTimeout(analyzer({ timeoutScale }), root)).toBe(10 * MINUTE_MS);
    expect(preparedAllowance(analyzer({ timeoutScale }), root)).toBe(5 * MINUTE_MS);
    expect(preparedAllowance(analyzer({ timeoutScale, configuredTimeout: true }), root)).toBe(0);
  });

  it('counts the files of every folder a memory scale says the analyzer reaches', () => {
    const { root } = git.createGitRepository(
      { ...sources(500), 'packages/kit/a.ts': '', 'packages/kit/b.ts': '' },
      { prefix: 'nitpicker-memory-' },
    );
    const reach = { perThousandFilesMegabytes: 1000, extensions: ['ts'] };
    const roots = (projectRoot: string) => [projectRoot, `${root}/packages`];

    expect(memoryEstimateMegabytes({ memoryScale: reach }, `${root}/src`)).toBe(500);
    expect(memoryEstimateMegabytes({ memoryScale: { ...reach, roots } }, `${root}/src`)).toBe(502);
    expect(
      preparedTimeout(
        analyzer({ timeoutScale: { ...SCALE, extensions: ['ts'], roots } }),
        `${root}/src`,
      ),
    ).toBe(preparedTimeout(analyzer({ timeoutScale: { ...SCALE, extensions: ['ts'] } }), root));
  });

  it('estimates an analyzer peak memory from the number of source files', () => {
    const { root } = git.createGitRepository(sources(1_500), { prefix: 'nitpicker-memory-' });
    const memoryScale = { perThousandFilesMegabytes: 600, extensions: ['ts'] };

    expect(memoryEstimateMegabytes({ memoryScale }, root)).toBe(900);
    expect(memoryEstimateMegabytes({}, root)).toBe(0);
    expect(preparedMemory(analyzer({ memoryScale }), root)).toBe(900);
  });

  it('adds the process base, and the program floor only where the project holds a program', () => {
    const { root } = git.createGitRepository(sources(500), { prefix: 'nitpicker-memory-' });
    const memoryScale = {
      perThousandFilesMegabytes: 1000,
      baseMegabytes: 150,
      programMegabytes: 2000,
      extensions: ['ts'],
    };

    expect(memoryEstimateMegabytes({ memoryScale }, root)).toBe(650);
    expect(
      memoryEstimateMegabytes({ memoryScale: { ...memoryScale, holdsProgram: () => true } }, root),
    ).toBe(2650);
    expect(
      memoryEstimateMegabytes({ memoryScale: { ...memoryScale, holdsProgram: () => false } }, root),
    ).toBe(650);
  });

  it("leaves out of the process's own memory a program that its child processes hold", () => {
    const { root } = git.createGitRepository(sources(500), { prefix: 'nitpicker-memory-' });
    const memoryScale = {
      perThousandFilesMegabytes: 1000,
      baseMegabytes: 150,
      programMegabytes: 2000,
      holdsProgram: () => true,
      extensions: ['ts'],
    };

    expect(memoryEstimate({ memoryScale }, root)).toEqual({ total: 2650, ownProcess: 2650 });
    expect(
      memoryEstimate({ memoryScale: { ...memoryScale, programInChildren: true } }, root),
    ).toEqual({ total: 2650, ownProcess: 650 });
    expect(memoryEstimate({}, root)).toEqual({ total: 0, ownProcess: 0 });
  });

  it('counts reached folders into its own process only while that process holds the program', () => {
    const { root } = git.createGitRepository(
      { ...sources(500), 'packages/kit/a.ts': '', 'packages/kit/b.ts': '' },
      { prefix: 'nitpicker-memory-' },
    );
    const memoryScale = {
      perThousandFilesMegabytes: 1000,
      programMegabytes: 2000,
      holdsProgram: () => true,
      roots: (projectRoot: string) => [projectRoot, `${root}/packages`],
      extensions: ['ts'],
    };
    const estimate = (changes: object) =>
      memoryEstimate({ memoryScale: { ...memoryScale, ...changes } }, `${root}/src`);

    expect(estimate({})).toEqual({ total: 2502, ownProcess: 2502 });
    expect(estimate({ programInChildren: true })).toEqual({ total: 2502, ownProcess: 500 });
    expect(estimate({ holdsProgram: () => false })).toEqual({ total: 502, ownProcess: 500 });
    expect(estimate({ programMegabytes: 0 })).toEqual({ total: 502, ownProcess: 500 });
  });

  it('counts the files of a package with its code at the root when git lists none', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-root-layout-'));
    try {
      writeFiles(root, {
        'index.tsx': '',
        'components/button.tsx': '',
        'views/page.ts': '',
        'node_modules/lib/index.ts': '',
        '.cache/old.ts': '',
        'package.json': '{}',
      });

      expect(projectFileCount(root, ['ts', 'tsx'])).toBe(3);
      expect(projectModuleCount(root, ['package.json'])).toBe(1);
      expect(preparedAllowance(analyzer({}), root)).toBe(2 * MINUTE_MS);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('counts the files git lists in a folder, tracked or not, and skips what git ignores', () => {
    const { root } = git.createGitRepository(
      {
        ...sources(2),
        '.gitignore': 'dist/\n',
        'src/gen/.gitignore': 'skip.ts\n',
        'src/gen/keep.ts': '',
        'src/view.tsx': '',
        '.storybook/main.ts': '',
      },
      { prefix: 'nitpicker-deadline-' },
    );
    writeFiles(root, { 'src/new.ts': '', 'dist/out.ts': '', 'src/gen/skip.ts': '' });

    expect(projectFileCount(root, ['ts', 'tsx'])).toBe(6);
    expect(gitListedCount(root, ['*.ts', '*.tsx'])).toBe(6);
  });

  it('counts a folder reached through a symbolic link as the folder it points to', () => {
    const { root } = git.createGitRepository(
      { ...sources(1), 'packages/kit/a.ts': '', 'packages/kit/b.ts': '' },
      { prefix: 'nitpicker-deadline-' },
    );
    writeFiles(root, { '.gitignore': 'packages/kit/skip.ts\n', 'packages/kit/skip.ts': '' });
    symlinkSync(path.join(root, 'packages', 'kit'), path.join(root, 'linked'), 'dir');

    expect(projectFileCount(path.join(root, 'linked'), ['ts'])).toBe(2);
  });

  it('leaves out the files of a registered submodule, which git lists only as its entry', () => {
    const library = git.createGitRepository(
      { 'lib.ts': '', 'lib/deep.ts': '' },
      { prefix: 'nitpicker-deadline-' },
    ).root;
    const { root } = git.createGitRepository(
      { ...sources(1), 'README.md': '' },
      { prefix: 'nitpicker-deadline-' },
    );
    fixtureGit(root, [
      '-c',
      'protocol.file.allow=always',
      'submodule',
      'add',
      '-q',
      library,
      'libs/lib',
    ]);

    expect(projectFileCount(root, ['ts'])).toBe(1);
    expect(projectFileCount(root, ['ts'])).toBe(gitListedCount(root, ['*.ts']));
  });

  it('counts every file of a folder when no extension is given, inside a repository or not', () => {
    const { root } = git.createGitRepository(
      { ...sources(2), 'README.md': '' },
      { prefix: 'nitpicker-deadline-' },
    );
    const plain = git.temporaryRoot('nitpicker-plain-');
    writeFiles(plain, { 'a.ts': '', 'b.md': '' });

    expect(projectFileCount(root, [])).toBe(3);
    expect(projectFileCount(plain, [])).toBe(2);
  });

  it.each([
    ['a repository', () => git.createGitRepository({}, { prefix: 'nitpicker-deadline-' }).root],
    ['a plain folder', () => git.temporaryRoot('nitpicker-plain-')],
  ])('leaves out the files a test excludes by their path in %s', (_, created) => {
    const root = created();
    const files = { ...sources(2), 'packages/kit/a.ts': '', 'packages/kit/fixtures/b.ts': '' };
    writeFiles(root, files);
    const isExcluded = (file: string): boolean => file.startsWith('fixtures/');

    expect(projectFileCount(root, ['ts'], isExcluded)).toBe(4);
    expect(projectFileCount(path.join(root, 'packages/kit'), ['ts'], isExcluded)).toBe(1);
  });

  it('counts no files in a folder that does not exist', () => {
    const { root } = git.createGitRepository(sources(2), { prefix: 'nitpicker-deadline-' });

    expect(projectFileCount(path.join(root, 'missing'), ['ts'])).toBe(0);
  });

  it('asks git for the files of a folder whose repository folder lies elsewhere', () => {
    const { root } = git.createGitRepository(
      { ...sources(2), 'README.md': '' },
      { prefix: 'nitpicker-deadline-' },
    );
    const gitDirectory = `${root}-git`;
    renameSync(path.join(root, '.git'), gitDirectory);
    vi.stubEnv('GIT_DIR', gitDirectory);
    vi.stubEnv('GIT_WORK_TREE', root);

    expect(projectFileCount(root, ['ts'])).toBe(2);
    expect(projectFileCount(root, ['ts'], (file) => file.endsWith('0.ts'))).toBe(1);
    rmSync(gitDirectory, { recursive: true, force: true });
  });
});
