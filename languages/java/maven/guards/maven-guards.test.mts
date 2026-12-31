import { compilerOf } from '../compile-sets/compiler-types.mts';
import type { GuardProject } from '../typed/module-run.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import { mavenModule } from '../test-support/maven-module.mts';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { argumentFileToken } from '../../builds/javac/javac-options.mts';
import { processorTool } from '../errorprone/maven-errorprone.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { lintPlan, runGuards } from './maven-guards.mts';

const roots: string[] = [];
const TOOLS = { forbiddenapis: ['/tools/forbiddenapis.jar', '/tools/asm.jar'] };

function workspace(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-guards-'));
  roots.push(root);
  return root;
}

function fakeJava(root: string, status: number): void {
  const home = path.join(root, 'jdk');
  mkdirSync(path.join(home, 'bin'), { recursive: true });
  const java = path.join(home, 'bin/java');
  writeFileSync(
    java,
    [
      '#!/bin/sh',
      `cat "\${1#@}" > '${path.join(root, 'java-arguments')}'`,
      "printf 'forbidden: String#getBytes()\\n'",
      "printf '1 error\\n' >&2",
      `exit ${String(status)}`,
    ].join('\n'),
  );
  chmodSync(java, 0o755);
  vi.stubEnv('JAVA_HOME', home);
}

function moduleOf(root: string, files: readonly string[]) {
  const basedir = path.join(root, 'app');
  const outputDirectory = path.join(basedir, 'target/classes');
  mkdirSync(basedir, { recursive: true });
  for (const name of files) {
    mkdirSync(path.dirname(path.join(outputDirectory, name)), { recursive: true });
    writeFileSync(path.join(outputDirectory, name), 'x');
  }
  writeFileSync(path.join(basedir, 'pom.xml'), '<project><artifactId>app</artifactId></project>');
  mkdirSync(path.join(basedir, 'target/nitpicker'), { recursive: true });
  return {
    module: mavenModule({ basedir }),
    reportDir: path.join(basedir, 'target/nitpicker'),
  };
}

function projectAt(projectRoot: string): GuardProject {
  return { projectRoot, baselineRoot: undefined, reactor: [] };
}

function guards(
  root: string,
  {
    files,
    mainCompile,
    stale = false,
    environment = {},
  }: { files: string[]; mainCompile: string[]; stale?: boolean; environment?: JavaEnvironment },
): string {
  const { module, reportDir } = moduleOf(root, files);
  if (stale) {
    writeFileSync(path.join(reportDir, 'forbidden-apis.txt'), 'forbidden: from an earlier run\n');
  }
  runGuards({
    engineFamilies: false,
    module,
    reportDir,
    tools: TOOLS,
    configs: {},
    pinned: {},
    classpaths: { mainCompile, testCompile: [], dependencies: [] },
    environment,
    project: projectAt(root),
  });
  return reportDir;
}

function expectedArguments({
  module,
  libraries,
}: {
  module: string;
  libraries: readonly string[];
}): string {
  return [
    '-cp',
    TOOLS.forbiddenapis.join(path.delimiter),
    'de.thetaphi.forbiddenapis.cli.CliMain',
    '-d',
    module,
    ...libraries.flatMap((library) => ['-c', library]),
    '-f',
    path.join(GRADLE_DIRECTORY, 'rules/forbidden-apis.txt'),
    '--allowmissingclasses',
  ]
    .map((token) => argumentFileToken(token))
    .join('\n');
}

beforeEach(() => {
  vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
});

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.skipIf(process.platform === 'win32')('runGuards forbiddenapis', () => {
  it('runs the lint of a module whose environment turns the engine off', () => {
    const root = workspace();
    fakeJava(root, 0);

    const reportDir = guards(root, {
      files: [],
      mainCompile: [],
      environment: { NITPICKER_ENGINE: 'off' },
    });

    expect(existsSync(path.join(reportDir, 'javac-lint.txt'))).toBe(true);
  });

  it.each([0, 1])('writes the forbiddenapis output when it exits with %i', (status) => {
    const root = workspace();
    fakeJava(root, status);

    const reportDir = guards(root, { files: ['demo/App.class'], mainCompile: [] });

    expect(readFileSync(path.join(reportDir, 'forbidden-apis.txt'), 'utf8')).toBe(
      'forbidden: String#getBytes()\n1 error\n',
    );
  });

  it('leaves forbiddenapis unstarted when the engine writes the report', () => {
    const root = workspace();
    fakeJava(root, 2);
    const home = path.join(root, 'jdk');
    mkdirSync(path.join(home, 'jmods'));
    const engine = path.join(root, 'engine');
    writeFileSync(
      engine,
      [
        '#!/bin/sh',
        '[ "$1" = forbidden-apis ] || exit 3',
        'while [ $# -gt 0 ]; do [ "$1" = --out ] && out="$2"; shift; done',
        'printf "from the engine\\n" > "$out"',
      ].join('\n'),
    );
    chmodSync(engine, 0o755);
    const { module, reportDir } = moduleOf(root, ['demo/App.class']);
    writeFileSync(
      path.join(reportDir, 'forbidden-apis-engine-log.txt'),
      'forbiddenapis runs: old\n',
    );

    runGuards({
      engineFamilies: false,
      module,
      reportDir,
      tools: TOOLS,
      configs: {},
      pinned: {},
      classpaths: { mainCompile: [], testCompile: [], dependencies: [] },
      environment: { NITPICKER_ENGINE: engine, JAVA_HOME: home },
      project: projectAt(root),
    });

    expect(readFileSync(path.join(reportDir, 'forbidden-apis.txt'), 'utf8')).toBe(
      'from the engine\n',
    );
    expect(readFileSync(path.join(reportDir, 'forbidden-apis-engine-log.txt'), 'utf8')).toBe(
      'the engine wrote this report\n',
    );
    expect(existsSync(path.join(root, 'java-arguments'))).toBe(false);
  });

  it('fails with the tool output when forbiddenapis exits with any other status', () => {
    const root = workspace();
    fakeJava(root, 2);

    expect(() => guards(root, { files: ['demo/App.class'], mainCompile: [] })).toThrow(
      new Error('forbiddenapis failed with exit code 2: 1 error\nforbidden: String#getBytes()'),
    );
  });

  it('passes the classes, the rule file and each library that exists on its own', () => {
    const root = workspace();
    fakeJava(root, 0);
    const first = path.join(root, 'first.jar');
    const second = path.join(root, 'second.jar');
    writeFileSync(first, '');
    writeFileSync(second, '');

    guards(root, {
      files: ['demo/App.class'],
      mainCompile: [first, path.join(root, 'missing.jar'), second],
    });

    expect(readFileSync(path.join(root, 'java-arguments'), 'utf8')).toBe(
      expectedArguments({
        module: path.join(root, 'app/target/classes'),
        libraries: [first, second],
      }),
    );
  });

  it('passes no library when none of the libraries exist', () => {
    const root = workspace();
    fakeJava(root, 0);

    guards(root, { files: ['demo/App.class'], mainCompile: [path.join(root, 'missing.jar')] });

    expect(readFileSync(path.join(root, 'java-arguments'), 'utf8')).toBe(
      expectedArguments({ module: path.join(root, 'app/target/classes'), libraries: [] }),
    );
  });

  it.each([
    ['only resources', ['application.properties', 'static/index.html']],
    ['no output at all', []],
  ])('does not run forbiddenapis or write its report for a module with %s', (_, files) => {
    const root = workspace();
    fakeJava(root, 0);

    const reportDir = guards(root, { files, mainCompile: [] });

    expect(existsSync(path.join(reportDir, 'forbidden-apis.txt'))).toBe(false);
    expect(existsSync(path.join(root, 'java-arguments'))).toBe(false);
  });

  it('removes the report of an earlier run when the module has no classes now', () => {
    const root = workspace();
    fakeJava(root, 0);

    const reportDir = guards(root, { files: [], mainCompile: [], stale: true });

    expect(existsSync(path.join(reportDir, 'forbidden-apis.txt'))).toBe(false);
  });
});

describe('lintPlan processor path', () => {
  const classpaths = {
    mainCompile: ['/m2/lombok.jar', '/m2/guava.jar'],
    testCompile: [],
    dependencies: [],
  };

  function plan(compiler: object, tools: Record<string, string[]> = {}): unknown {
    const root = workspace();
    const { module } = moduleOf(root, []);
    return lintPlan({
      module: { ...module, compiler: compilerOf(compiler) },
      classpaths,
      tools,
      project: projectAt(root),
    })['processorPath'];
  }

  it('takes the compile classpath when the pom names no processors', () => {
    expect(plan({})).toEqual(classpaths.mainCompile);
  });

  it('takes only the configured processors when the pom names some', () => {
    const compiler = { processorPaths: ['org.projectlombok:lombok:1.18.30'] };
    const tools: Record<string, string[]> = {};
    const name = textOf(processorTool(compiler)?.name);
    tools[name] = ['/m2/lombok-processor.jar'];

    expect(plan(compiler, tools)).toEqual(['/m2/lombok-processor.jar']);
  });

  it('takes no processor when annotation processing is off', () => {
    expect(plan({ proc: 'none' })).toEqual([]);
  });

  it('plans the test lint with the test class path, the test class directory and the test compiler', () => {
    const root = workspace();
    const { module } = moduleOf(root, []);
    const testOutputDirectory = path.join(module.basedir, 'target/test-classes');
    const compiler = {
      release: '17',
      compilerArgs: ['-parameters'],
      test: { release: '21', compilerArgs: ['--add-reads', 'app=ALL-UNNAMED'] },
    };
    const lintClasspaths = {
      mainCompile: ['/m2/a.jar'],
      testCompile: ['/m2/a.jar', '/m2/junit.jar'],
      dependencies: [],
    };
    const { tests } = lintPlan({
      module: { ...module, compiler: compilerOf(compiler), testOutputDirectory },
      classpaths: lintClasspaths,
      tools: {},
      project: projectAt(root),
    });

    expect(tests).toEqual([
      {
        name: 'test',
        classDirectory: testOutputDirectory,
        classpath: [module.outputDirectory, '/m2/a.jar', '/m2/junit.jar'],
        compiler: { release: '21', args: ['--add-reads', 'app=ALL-UNNAMED'] },
        generatedSources: [
          path.join(module.basedir, 'target/generated-test-sources/test-annotations'),
        ],
        processorPath: ['/m2/a.jar', '/m2/junit.jar'],
        sources: [],
      },
    ]);
  });

  it('lints the tests at the level of the main code when the test compiler names none', () => {
    const root = workspace();
    const { module } = moduleOf(root, []);
    const compiler = compilerOf({ release: '17', test: { source: '8', target: '8' } });
    const { tests } = lintPlan({
      module: { ...module, compiler },
      classpaths: { mainCompile: [], testCompile: [], dependencies: [] },
      tools: {},
      project: projectAt(root),
    });

    expect(fieldOf(listOf(tests)[0], 'compiler')).toEqual({
      release: '17',
      source: '8',
      target: '8',
      args: [],
    });
  });
});
