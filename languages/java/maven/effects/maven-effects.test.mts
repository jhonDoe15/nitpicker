import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  openBuildSessions,
  stopSessions,
} from '../../../../shared/engine/module/session/build-sessions.mts';
import { SESSIONS_VARIABLE } from '../../../../shared/engine/module/session/session-launch.mts';
import { fakeSessionEngine } from '../../../../shared/engine/module/session/test-support/fake-session-engine.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn, SpawnResult } from '../../adapters/typed/java-values.mts';
import { compiledBy, startMavenEffects } from './maven-effects-engine.mts';
import { effectsJava } from './maven-effects.mts';

type Call = { readonly command: string; readonly args: readonly string[] };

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
  return (command, args): SpawnResult => {
    const argumentFile =
      args[0]?.startsWith('@') === true ? readFileSync(args[0].slice(1), 'utf8') : '';
    const lines = argumentFile.split('\n').map((line) => line.replaceAll('"', ''));
    calls.push({ command, args: lines });
    return spawnResult({
      status: 0,
      stderr: `java.vendor = Test\njava.version = ${String(feature)}.0.1\nopenjdk version "${String(feature)}.0.1"`,
    });
  };
}

function unavailableOf(output: string): unknown {
  return fieldOf(parseJson(readFileSync(output, 'utf8')), 'unavailable');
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

function consumerIn(root: string, mainCompile: string[]) {
  const basedir = path.join(root, 'web');
  mkdirSync(path.join(basedir, 'target', 'nitpicker'), { recursive: true });
  return {
    module: { basedir, outputDirectory: path.join(basedir, 'target', 'classes') },
    classpaths: { mainCompile, mainRuntime: [], testCompile: [], testRuntime: [] },
  };
}

function submittedNeeds(sessions: string): number[] {
  return readdirSync(sessions, { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('effects-module.json'))
    .map((file) => parseJson(readFileSync(path.join(sessions, file), 'utf8')))
    .map((request) => listOf(fieldOf(request, 'needs')).length)
    .toSorted((left, right) => left - right);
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

describe('startMavenEffects', () => {
  it('runs every module in one engine run', () => {
    const root = projectWith({});
    const { module, classpaths, library } = analyzedIn(root);
    const home = jdkIn(root);
    const { log, environment } = engineIn(root, 0);
    vi.stubEnv('JAVA_HOME', home);

    startMavenEffects({
      projectRoot: root,
      environment,
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }],
      effectsOptions: ['flag=1', `skipped=2@${path.join(root, 'other')}`],
    })();

    expect(
      readFileSync(path.join(module.basedir, 'target', 'nitpicker', 'effects.json'), 'utf8'),
    ).toBe('{}\n');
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

  it('takes the module folder as the build without a project root', () => {
    const root = projectWith({});
    const { module, classpaths, library } = analyzedIn(root);
    const { log, environment } = engineIn(root, 0);
    vi.stubEnv('JAVA_HOME', jdkIn(root));

    startMavenEffects({ environment, spawn: javaSpawn(21), analyzed: [{ module, classpaths }] })();

    const [first] = listOf(
      fieldOf(fieldOf(JSON.parse(readFileSync(log, 'utf8')), 'request'), 'modules'),
    );
    expect(fieldOf(first, 'dependency')).toEqual([library]);
  });

  it('reports the rules as not run when the engine fails, and ignores options that are no list', () => {
    const root = projectWith({});
    const { module, classpaths, library } = analyzedIn(root);
    const home = jdkIn(root);
    const { log, environment } = engineIn(root, 3);
    vi.stubEnv('JAVA_HOME', '');

    startMavenEffects({
      projectRoot: root,
      environment: { ...environment, JAVA_HOME: home },
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }],
    })();

    expect(unavailableOf(path.join(module.basedir, 'target', 'nitpicker', 'effects.json'))).toBe(
      'The effects rules did not run: the engine failed: exit status 3',
    );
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

  it('runs nothing without a module, and reports the rules as not run without a JDK for them', () => {
    const root = projectWith({});
    const { module, classpaths } = analyzedIn(root);
    const { log, environment } = engineIn(root, 0);
    vi.stubEnv('JAVA_HOME', '');

    startMavenEffects({ projectRoot: root, environment, spawn: javaSpawn(21), analyzed: [] })();
    startMavenEffects({
      projectRoot: root,
      environment,
      spawn: javaSpawn(8),
      analyzed: [{ module, classpaths }],
    })();

    expect(existsSync(log)).toBe(false);
    expect(unavailableOf(path.join(module.basedir, 'target', 'nitpicker', 'effects.json'))).toBe(
      `The effects rules did not run: ${JAVA_8_NOTE}`,
    );
  });

  it('reports the rules as not run, with no Java fallback, when the engine is off', () => {
    const root = projectWith({});
    const { module, classpaths } = analyzedIn(root);
    const home = jdkIn(root);
    vi.stubEnv('JAVA_HOME', home);

    startMavenEffects({
      projectRoot: root,
      environment: { NITPICKER_ENGINE: 'off' },
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }],
    })();

    expect(unavailableOf(path.join(module.basedir, 'target', 'nitpicker', 'effects.json'))).toBe(
      'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off)',
    );
  });
});

describe('startMavenEffects with an engine session', () => {
  it('finds a jar in any folder of an answered module, and beside the classes of a Maven one', () => {
    const root = projectWith({});
    const { module } = analyzedIn(root);
    const jar = path.join(module.basedir, 'target/libs/app.jar');
    const located = { ...module, buildDirectory: path.join(module.basedir, 'target') };
    const answered = {
      sets: [],
      otherSets: [],
      writtenFolders: [],
      dependencies: [],
      projectRoot: root,
      buildFolders: [],
    };

    expect(compiledBy(jar, located)).toBe(false);
    expect(compiledBy(jar, { ...located, answered })).toBe(true);
    expect(compiledBy(path.join(root, 'app.jar'), { ...located, answered })).toBe(false);
    expect(compiledBy(path.join(module.basedir, 'target/app.jar'), located)).toBe(true);
  });

  it('runs the modules itself when the session ends without their reports', () => {
    const root = projectWith({});
    const { module, classpaths } = analyzedIn(root);
    const { environment } = engineIn(root, 0);
    const session = fakeSessionEngine(root);
    const binary = path.join(root, 'either-engine');
    writeFileSync(
      binary,
      `#!/bin/sh\ncase "$*" in *" session --inbox "*) exec "${session.binary}" "$@";; esac\n` +
        `exec "${environment.NITPICKER_ENGINE}" "$@"\n`,
    );
    chmodSync(binary, 0o755);
    const sessions = openBuildSessions({})?.directory ?? '';
    const consumer = consumerIn(root, [
      module.outputDirectory,
      path.join(module.basedir, 'target', 'app-1.jar'),
      path.join(root, 'lib', 'other.jar'),
    ]);
    vi.stubEnv(SESSIONS_VARIABLE, sessions);
    vi.stubEnv('JAVA_HOME', jdkIn(root));

    const join = startMavenEffects({
      projectRoot: root,
      environment: { ...environment, NITPICKER_ENGINE: binary },
      spawn: javaSpawn(21),
      analyzed: [{ module, classpaths }, consumer],
    });
    const needs = submittedNeeds(sessions);
    stopSessions(sessions);
    join();

    expect(needs).toEqual([0, 1]);
    expect(
      readFileSync(path.join(module.basedir, 'target', 'nitpicker', 'effects.json'), 'utf8'),
    ).toBe('{}\n');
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
