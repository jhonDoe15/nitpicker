import type { SpawnSyncReturns } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { mavenEffectsOnEngine } from './maven-effects-engine.mts';
import { effectsJava, runEffects } from './maven-effects.mts';

type Call = { readonly command: string; readonly args: readonly string[]; readonly input: string };

const projectWith = useTempProjects('nitpicker-maven-effects-');
const ENGINE_LOG = 'NITPICKER_TEST_ENGINE_LOG';
const ENGINE_STATUS = 'NITPICKER_TEST_ENGINE_STATUS';
const ENGINE_SCRIPT = [
  `#!${process.execPath}`,
  "const { readFileSync, writeFileSync } = require('node:fs');",
  'const request = JSON.parse(readFileSync(process.argv[3], "utf8"));',
  'const jdk = process.argv[process.argv.indexOf("--jdk") + 1];',
  `writeFileSync(process.env.${ENGINE_LOG}, JSON.stringify({ request, jdk }));`,
  `if (process.env.${ENGINE_STATUS} === '0') {`,
  '  for (const { output } of request.modules) writeFileSync(output, "{}\\n");',
  '}',
  `process.exit(Number(process.env.${ENGINE_STATUS}));`,
].join('\n');
const JAVA_SCRIPT = [
  `#!${process.execPath}`,
  'process.stderr.write(\'openjdk version "21.0.1"\\n\');',
].join('\n');
const JAVA_8_NOTE =
  'The effects engine needs JDK 17 or newer to run, and java is JDK 8. nitpicker found no JDK 17 or newer in ' +
  'JAVA_HOME, the JAVA_HOME_<N>_X64 variables, ~/.m2/toolchains.xml, SDKMAN, /usr/lib/jvm or ' +
  '/Library/Java/JavaVirtualMachines. Install one there; the project keeps compiling for its own release';

function javaSpawn(feature: number, calls: Call[] = []): JavaSpawn {
  return (command, args): SpawnSyncReturns<string> => {
    const argumentFile =
      args[0]?.startsWith('@') === true ? readFileSync(args[0].slice(1), 'utf8') : '';
    const lines = argumentFile.split('\n').map((line) => line.replaceAll('"', ''));
    const input = argumentFile.includes('nitpicker.effects.Effects')
      ? readFileSync(lines.at(-1) ?? '', 'utf8')
      : '';
    calls.push({ command, args: lines, input });
    return spawnResult({
      status: 0,
      stderr: `java.vendor = Test\njava.version = ${String(feature)}.0.1\nopenjdk version "${String(feature)}.0.1"`,
    });
  };
}

function analyzedIn(root: string) {
  const basedir = path.join(root, 'app');
  const outputDirectory = path.join(basedir, 'target', 'classes');
  const library = path.join(basedir, 'lib.jar');
  mkdirSync(outputDirectory, { recursive: true });
  mkdirSync(path.join(basedir, 'target', 'nitpicker'));
  writeFileSync(library, '');
  return {
    module: { basedir, outputDirectory, coordinates: 'a:b', packaging: 'jar', buildDirectory: '' },
    classpaths: { mainCompile: [library], mainRuntime: [], testCompile: [], testRuntime: [] },
    library,
  };
}

function jdkIn(root: string) {
  const home = path.join(root, 'jdk');
  mkdirSync(path.join(home, 'bin'), { recursive: true });
  mkdirSync(path.join(home, 'jmods'));
  writeFileSync(path.join(home, 'bin', 'java'), '');
  return realpathSync(home);
}

function engineIn(root: string, status: number) {
  const engine = path.join(root, 'nitpicker-engine');
  const log = path.join(root, 'engine-log.json');
  writeFileSync(engine, ENGINE_SCRIPT);
  chmodSync(engine, 0o755);
  return {
    log,
    environment: { NITPICKER_ENGINE: engine, [ENGINE_LOG]: log, [ENGINE_STATUS]: String(status) },
  };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('mavenEffectsOnEngine', () => {
  it('runs every module in one engine run and names the modules the engine analysed', () => {
    const root = projectWith({});
    const { module, classpaths, library } = analyzedIn(root);
    const home = jdkIn(root);
    const { log, environment } = engineIn(root, 0);
    vi.stubEnv('JAVA_HOME', home);

    const done = mavenEffectsOnEngine({
      projectRoot: root,
      environment,
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }],
      effectsOptions: ['flag=1', `skipped=2@${path.join(root, 'other')}`],
    });

    expect([...done]).toEqual([module.basedir]);
    expect(JSON.parse(readFileSync(log, 'utf8'))).toEqual({
      jdk: home,
      request: {
        modules: [
          {
            id: module.basedir,
            main: [module.outputDirectory],
            classpath: [library],
            dependency: [library],
            resources: [],
            options: { flag: '1' },
            output: path.join(module.basedir, 'target', 'nitpicker', 'effects.json'),
          },
        ],
      },
    });
  });

  it('names no module when the engine fails, and ignores options that are no list', () => {
    const root = projectWith({});
    const { module, classpaths, library } = analyzedIn(root);
    const home = jdkIn(root);
    const { log, environment } = engineIn(root, 3);
    vi.stubEnv('JAVA_HOME', '');
    const notes: string[] = [];

    const done = mavenEffectsOnEngine({
      projectRoot: root,
      environment: { ...environment, JAVA_HOME: home },
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }],
      log: {
        write: (text: string) => {
          notes.push(text);
        },
      },
    });

    expect([...done]).toEqual([]);
    expect(notes).toEqual([
      'nitpicker: the engine did not run the effects rules, the ASM pass runs them: exit status 3\n',
    ]);
    expect(JSON.parse(readFileSync(log, 'utf8'))).toEqual({
      jdk: home,
      request: {
        modules: [
          {
            id: module.basedir,
            main: [module.outputDirectory],
            classpath: [library],
            dependency: [library],
            resources: [],
            options: {},
            output: path.join(module.basedir, 'target', 'nitpicker', 'effects.json'),
          },
        ],
      },
    });
  });

  it('runs nothing without a module to analyse or a JDK for the rules', () => {
    const root = projectWith({});
    const { module, classpaths } = analyzedIn(root);
    const { log, environment } = engineIn(root, 0);
    vi.stubEnv('JAVA_HOME', '');

    const none = mavenEffectsOnEngine({
      projectRoot: root,
      environment,
      spawn: javaSpawn(21),
      analyzed: [],
    });
    const old = mavenEffectsOnEngine({
      projectRoot: root,
      environment,
      spawn: javaSpawn(8),
      analyzed: [{ module, classpaths }],
    });

    expect([...none, ...old]).toEqual([]);
    expect(existsSync(log)).toBe(false);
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
      environment: { XDG_CACHE_HOME: path.join(root, 'cache') },
      ...overrides,
    };
  }

  it('writes the rules as unavailable when no JDK fits', () => {
    const root = projectWith({});
    const run = context(root, { spawn: javaSpawn(8) });
    vi.stubEnv('JAVA_HOME', '');

    runEffects(run);

    expect(readFileSync(path.join(run.reportDir, 'effects.json'), 'utf8')).toBe(
      `${JSON.stringify({ unavailable: `${JAVA_8_NOTE}; its rules did not run` })}\n`,
    );
  });

  it('runs the ASM pass over the module with the options it is given', () => {
    const root = projectWith({});
    const calls: Call[] = [];
    const run = context(root, { spawn: javaSpawn(21, calls), options: ['flag=1'] });
    vi.stubEnv('JAVA_HOME', '');

    const [library = ''] = run.classpaths.mainCompile;

    runEffects(run);

    const pass = calls.at(-1);
    expect(pass?.command).toBe('java');
    expect(pass?.args.at(-3)).toBe('nitpicker.effects.Effects');
    expect(pass?.args.at(-2)).toBe(path.join(run.reportDir, 'effects.json'));
    expect(pass?.input).toBe(
      [
        `main ${run.module.outputDirectory}`,
        `classpath ${library}`,
        `dependency ${library}`,
        'option flag=1',
        '',
      ].join('\n'),
    );
  });

  it('runs the ASM pass with no options when none are given', () => {
    const root = projectWith({});
    const calls: Call[] = [];
    const run = context(root, { spawn: javaSpawn(21, calls) });
    vi.stubEnv('JAVA_HOME', '');

    const [library = ''] = run.classpaths.mainCompile;

    runEffects(run);

    expect(calls.at(-1)?.input).toBe(
      [
        `main ${run.module.outputDirectory}`,
        `classpath ${library}`,
        `dependency ${library}`,
        '',
      ].join('\n'),
    );
  });
});

describe('effectsJava', () => {
  it('probes with the given spawn, or with spawnSync when there is none', () => {
    const root = projectWith({ 'bin/java': JAVA_SCRIPT });
    const java = path.join(root, 'bin', 'java');
    chmodSync(java, 0o755);
    vi.stubEnv('JAVA_HOME', root);
    vi.stubEnv('XDG_CACHE_HOME', path.join(root, 'cache'));
    const calls: Call[] = [];

    expect(effectsJava({ spawn: javaSpawn(21, calls), environment: {} })).toEqual({ java });
    expect(effectsJava({ environment: {} })).toEqual({ java });
    expect(calls.map(({ command }) => command)).toEqual([java]);
  });
});
