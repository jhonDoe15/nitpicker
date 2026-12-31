import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mavenModule } from '../../test-support/maven-module.mts';
import { buildAndTest, buildOrSkipTests } from '../maven-test-phase.mts';
import { dependencyFolder } from '../maven-build-arguments.mts';
import { type ReactorModule, threadArguments, withSequentialRetry } from './parallel-build.mts';

const roots: string[] = [];
const PARENT = mavenModule({ packaging: 'pom' });
const TWO_MODULES = [PARENT, mavenModule(), mavenModule()];

function folder(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-parallel-'));
  roots.push(root);
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function threads(
  reactor: readonly ReactorModule[],
  { projectRoot = folder(), environment = {}, slots = 4 } = {},
): string[] {
  return threadArguments({ projectRoot, reactor, environment }, slots);
}

describe('threadArguments', () => {
  it.each([
    { slots: 4, expected: '2' },
    { slots: 2, expected: '2' },
  ])('gives each module a thread, up to the $slots slots', ({ slots, expected }) => {
    expect(threads(TWO_MODULES, { slots })).toEqual(['--threads', expected]);
  });

  it.each([
    ['one slot', TWO_MODULES, 1],
    ['one module that builds classes', [PARENT, mavenModule()], 4],
    [
      'a parent whose plugins may not run in parallel',
      [{ ...PARENT, parallelPlugins: false }, mavenModule(), mavenModule()],
      4,
    ],
  ] as const)('builds one module at a time with %s', (_name, modules, slots) => {
    expect(threads(modules, { slots })).toEqual([]);
  });

  it('builds one module at a time when one reads a folder outside itself', () => {
    const reader = mavenModule({ links: { artifacts: [], paths: ['/project/shared'] } });

    expect(threads([PARENT, reader, mavenModule()])).toEqual([]);
  });

  it.each(['-T1C', '"-T1C"', '-B\n--threads\n2'])(
    'keeps the threads the project sets with %s, also from a folder above',
    (config) => {
      const root = folder();
      const projectRoot = path.join(root, 'backend');
      mkdirSync(path.join(root, '.mvn'));
      mkdirSync(projectRoot);
      writeFileSync(path.join(root, '.mvn/maven.config'), config);

      expect(threads(TWO_MODULES, { projectRoot })).toEqual([]);
      expect(threads(TWO_MODULES, { projectRoot: root })).toEqual([]);
    },
  );

  it('keeps the threads the environment sets', () => {
    expect(threads(TWO_MODULES, { environment: { MAVEN_ARGS: '-T 2' } })).toEqual([]);
  });

  it.each([
    { heap: '-Xmx768m', expected: [] },
    { heap: '-Xmx1g', expected: ['--threads', '2'] },
  ])(
    'gives each thread half a gigabyte of the heap the user set to $heap',
    ({ heap, expected }) => {
      const projectRoot = folder();
      mkdirSync(path.join(projectRoot, '.mvn'));
      writeFileSync(path.join(projectRoot, '.mvn/jvm.config'), heap);
      const modules = [...TWO_MODULES, mavenModule()];

      expect(threads(modules, { projectRoot })).toEqual(expected);
      expect(threads(modules, { environment: { MAVEN_OPTS: heap } })).toEqual(expected);
    },
  );
});

describe('withSequentialRetry', () => {
  const PARALLEL = ['--threads', '2'];

  it('builds once when the parallel build succeeds', () => {
    const build = vi.fn();

    withSequentialRetry(PARALLEL, { work: folder(), build });

    expect(build.mock.calls).toEqual([[PARALLEL]]);
  });

  it('builds again without threads and without the lists of the failed build', () => {
    const work = folder();
    const seen: boolean[] = [];
    const build = (threads: readonly string[]) => {
      seen.push(existsSync(dependencyFolder(work)));
      mkdirSync(dependencyFolder(work), { recursive: true });
      if (threads.length > 0) {
        throw new Error('two modules wrote one file');
      }
    };

    withSequentialRetry(PARALLEL, { work, build });

    expect(seen).toEqual([false, false]);
  });

  it.each([
    ['a build without threads', [], new Error('it does not compile')],
    ['a build the user stopped', PARALLEL, Object.assign(new Error('^C'), { interrupted: true })],
    ['a build that ran out of time', PARALLEL, Object.assign(new Error('late'), { timedOut: {} })],
  ])('reports the failure of %s at once', (_name, threads, failure) => {
    const build = vi.fn(() => {
      throw failure;
    });

    expect(() => {
      withSequentialRetry(threads, { work: folder(), build });
    }).toThrow(failure);
    expect(build).toHaveBeenCalledTimes(1);
  });
});

describe('the build of a project with two modules', () => {
  function threadsOf({ quick, archunit }: { quick: boolean; archunit: boolean }): string[] {
    const root = folder();
    writeFileSync(path.join(root, 'ArchTest.java'), archunit ? 'com.tngtech.archunit' : '');
    const modules = [mavenModule({ testSourceRoots: [root] }), mavenModule()];
    const calls: (readonly string[])[] = [];
    buildAndTest({
      projectRoot: root,
      maven: 'mvn',
      work: root,
      timeoutMs: undefined,
      quick,
      pinned: { jacoco: '0.8.12' },
      modules,
      reactor: modules,
      environment: {},
      spawn: (_command, args) => {
        calls.push(args);
        return { status: 0, stdout: '', stderr: '' };
      },
    });
    return calls.flat().filter((argument) => argument === '--threads');
  }

  it.each([
    { quick: true, archunit: false, runs: 'no tests', threads: ['--threads'] },
    { quick: true, archunit: true, runs: 'the ArchUnit tests', threads: [] },
    { quick: false, archunit: false, runs: 'every test', threads: [] },
  ])('passes $threads when it runs $runs', ({ quick, archunit, threads }) => {
    expect(threadsOf({ quick, archunit })).toEqual(threads);
  });

  it('builds one module at a time after the tests of a full run timed out', () => {
    const root = folder();
    const modules = [mavenModule({ testSourceRoots: [root] }), mavenModule()];
    const calls: (readonly string[])[] = [];
    const late = Object.assign(new Error('late'), { code: 'ETIMEDOUT' });
    const spawn = (_command: string, args: readonly string[]) => {
      calls.push(args);
      return calls.length === 1
        ? { status: null, stdout: '', stderr: '', error: late }
        : { status: 0, stdout: '', stderr: '' };
    };

    buildOrSkipTests(
      {
        ...{ projectRoot: root, maven: 'mvn', work: root, timeoutMs: 1000, quick: false },
        ...{ pinned: { jacoco: '0.8.12' }, modules, reactor: modules, environment: {}, spawn },
      },
      { snapshot: 'base' },
    );

    expect(calls).toHaveLength(2);
    expect(calls.flat()).not.toContain('--threads');
  });
});

describe('a build that reuses the compile of the project', () => {
  function reusing(failure: Error | undefined) {
    const root = folder();
    const modules = [mavenModule()];
    const skips: (readonly string[])[] = [];
    const discard = vi.fn();
    const run = () => {
      buildAndTest({
        projectRoot: root,
        maven: 'mvn',
        work: root,
        timeoutMs: undefined,
        quick: true,
        pinned: { jacoco: '0.8.12' },
        modules,
        reactor: [],
        environment: {},
        built: { discard },
        spawn: (_command, args) => {
          skips.push(args.filter((argument) => /^-Dmaven\.(?:main|test)\.skip/u.test(argument)));
          return failure !== undefined && skips.length === 1
            ? { status: null, stdout: '', stderr: '', error: failure }
            : { status: 0, stdout: '', stderr: '' };
        },
      });
    };
    return { run, skips, discard, root };
  }

  const REUSED = ['-Dmaven.main.skip=true', '-Dmaven.test.skip=true'];

  it('skips the compile', () => {
    const { run, skips, discard } = reusing(undefined);

    run();

    expect(skips).toEqual([REUSED]);
    expect(discard).not.toHaveBeenCalled();
  });

  it('compiles again when the reused build fails, without the lists of the failed one', () => {
    const { run, skips, discard, root } = reusing(new Error('broken'));
    const left = path.join(dependencyFolder(root), 'demo');
    mkdirSync(left, { recursive: true });

    run();

    expect(existsSync(left)).toBe(false);

    expect(skips).toEqual([REUSED, ['-Dmaven.test.skip=false']]);
    expect(discard).toHaveBeenCalledTimes(1);
  });

  it('does not compile again after running out of time', () => {
    const { run, skips } = reusing(Object.assign(new Error('late'), { code: 'ETIMEDOUT' }));

    expect(run).toThrow('did not finish');
    expect(skips).toEqual([REUSED]);
  });
});
