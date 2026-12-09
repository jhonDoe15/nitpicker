import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mavenEffectsOnEngine } from './maven-effects-engine.mts';
import { effectsJava, runEffects } from './maven-effects.mts';

type Choice = { java?: string; problem?: string };
type Recorded = { first: unknown; second: unknown };

const mocks = vi.hoisted(() => {
  const state: {
    choice: Choice;
    jdks: unknown[];
    engine: Recorded[];
    engineResult: boolean;
    passes: unknown[];
  } = { choice: {}, jdks: [], engine: [], engineResult: true, passes: [] };
  return state;
});

vi.mock('../errorprone/maven-jdk.mts', () => ({
  minimumJava: ({ spawn }: { spawn: unknown }) => {
    mocks.jdks.push(spawn);
    return mocks.choice;
  },
}));
vi.mock('../../builds/effects/effects-engine.mts', () => ({
  effectsOnEngine: (first: unknown, second: unknown) => {
    mocks.engine.push({ first, second });
    return mocks.engineResult;
  },
}));
vi.mock('../../builds/effects/asm-pass.mts', () => ({
  EFFECTS_TOOL: 'The effects engine',
  EFFECTS_RELEASE: 17,
  runAsmPass: (run: unknown) => mocks.passes.push(run),
}));

const roots: string[] = [];

function temporaryRoot() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-effects-'));
  roots.push(root);
  return root;
}

function analyzedIn(root: string) {
  const basedir = path.join(root, 'app');
  const outputDirectory = path.join(basedir, 'target', 'classes');
  const library = path.join(basedir, 'lib.jar');
  mkdirSync(outputDirectory, { recursive: true });
  writeFileSync(library, '');
  return {
    module: { basedir, outputDirectory, coordinates: 'a:b', packaging: 'jar', buildDirectory: '' },
    classpaths: { mainCompile: [library], mainRuntime: [], testCompile: [], testRuntime: [] },
    library,
  };
}

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
  mocks.choice = {};
  mocks.jdks = [];
  mocks.engine = [];
  mocks.engineResult = true;
  mocks.passes = [];
});

describe('mavenEffectsOnEngine', () => {
  it('runs every module in one engine run and names the modules the engine analysed', () => {
    const root = temporaryRoot();
    const { module, classpaths, library } = analyzedIn(root);
    const java = path.join(root, 'jdk', 'bin', 'java');
    mkdirSync(path.dirname(java), { recursive: true });
    writeFileSync(java, '');
    mocks.choice = { java };

    const done = mavenEffectsOnEngine({
      projectRoot: root,
      environment: {},
      analyzed: [{ module, classpaths }],
      effectsOptions: ['flag=1', `skipped=2@${path.join(root, 'other')}`],
    });

    expect([...done]).toEqual([module.basedir]);
    expect(mocks.engine).toEqual([
      {
        first: [
          {
            id: module.basedir,
            lines: [
              `main ${module.outputDirectory}`,
              `classpath ${library}`,
              `dependency ${library}`,
              'option flag=1',
            ],
            output: path.join(module.basedir, 'target', 'nitpicker', 'effects.json'),
          },
        ],
        second: { javaHome: path.join(root, 'jdk'), environment: {} },
      },
    ]);
  });

  it('names no module when the engine did not run, and ignores options that are no list', () => {
    const root = temporaryRoot();
    const { module, classpaths, library } = analyzedIn(root);
    mocks.choice = { java: 'java' };
    mocks.engineResult = false;

    const done = mavenEffectsOnEngine({
      projectRoot: root,
      environment: { JAVA_HOME: '' },
      analyzed: [{ module, classpaths }],
    });

    expect([...done]).toEqual([]);
    expect(mocks.engine).toHaveLength(1);
    expect(mocks.engine[0]?.first).toEqual([
      {
        id: module.basedir,
        lines: [`main ${module.outputDirectory}`, `classpath ${library}`, `dependency ${library}`],
        output: path.join(module.basedir, 'target', 'nitpicker', 'effects.json'),
      },
    ]);
  });

  it('runs nothing without a modules to analyse or a JDK for the rules', () => {
    const root = temporaryRoot();
    const { module, classpaths } = analyzedIn(root);
    mocks.choice = { java: 'java' };

    expect([...mavenEffectsOnEngine({ projectRoot: root, environment: {}, analyzed: [] })]).toEqual(
      [],
    );
    mocks.choice = { problem: 'no JDK' };
    expect([
      ...mavenEffectsOnEngine({
        projectRoot: root,
        environment: {},
        analyzed: [{ module, classpaths }],
      }),
    ]).toEqual([]);
    expect(mocks.engine).toEqual([]);
  });
});

describe('runEffects', () => {
  function context(root: string, overrides: object) {
    const { module, classpaths } = analyzedIn(root);
    const tools = { effects: [path.join(root, 'missing.jar')] };
    return {
      module,
      reportDir: path.join(module.basedir, 'target', 'nitpicker'),
      tools,
      pinned: { asm: '9.9' },
      classpaths,
      environment: {},
      ...overrides,
    };
  }

  it('writes the rules as unavailable when no JDK fits', () => {
    const root = temporaryRoot();
    const run = context(root, {});
    mkdirSync(run.reportDir, { recursive: true });
    mocks.choice = { problem: 'The effects engine needs JDK 17' };

    runEffects(run);

    expect(readFileSync(path.join(run.reportDir, 'effects.json'), 'utf8')).toBe(
      '{"unavailable":"The effects engine needs JDK 17; its rules did not run"}\n',
    );
    expect(mocks.passes).toEqual([]);
  });

  it('runs the ASM pass over the module with no options when none are given', () => {
    const root = temporaryRoot();
    const run = context(root, { timeoutMs: 500 });
    mocks.choice = { java: '/jdk/bin/java' };

    runEffects(run);

    expect(mocks.passes).toEqual([
      {
        lines: [
          `main ${run.module.outputDirectory}`,
          `classpath ${run.classpaths.mainCompile[0]}`,
          `dependency ${run.classpaths.mainCompile[0]}`,
        ],
        output: path.join(run.reportDir, 'effects.json'),
        java: '/jdk/bin/java',
        libraries: [],
        asm: '9.9',
        cwd: run.module.basedir,
        timeoutMs: 500,
        environment: {},
      },
    ]);
  });
});

describe('effectsJava', () => {
  it('probes with the given spawn, or with spawnSync when there is none', () => {
    const spawn = vi.fn();
    mocks.choice = { java: 'java' };

    expect(effectsJava({ spawn, environment: {} })).toEqual({ java: 'java' });
    effectsJava({ environment: {} });

    expect(mocks.jdks).toEqual([spawn, spawnSync]);
  });
});
