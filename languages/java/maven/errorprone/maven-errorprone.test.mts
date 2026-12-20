import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { defined } from '../../builds/test-support/defined.mts';
import { processorOutput, runErrorProne, runnerFlags } from './maven-errorprone.mts';
import { processorPath, processorTool } from './processor-path.mts';

const NOW = 1_000_000;
const LEVEL = { release: undefined, source: undefined, target: undefined };
const projectWith = useTempProjects('nitpicker-maven-errorprone-');

function contextFor(files: Readonly<Record<string, string>>, version: string) {
  const basedir = projectWith(files);
  const probes: string[] = [];
  const spawn: JavaSpawn = (command) => {
    probes.push(command);
    return spawnResult({ status: 0, stdout: '', stderr: version });
  };
  const context = {
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      sourceRoots: [path.join(basedir, 'src/main/java')],
      testSourceRoots: [],
      compiler: {},
    },
    reportDir: path.join(basedir, 'target/nitpicker'),
    tools: { errorprone: [] },
    classpaths: { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] },
    configs: {},
    spawn,
    environment: { PATH: '' },
  };
  return { context, probes };
}

const MODULAR = {
  'src/main/java/module-info.java': 'module demo {}',
  'src/main/java/demo/A.java': 'package demo; class A {}',
};
const UNREADABLE = 'no version here';
const NO_SOURCES = { 'src/main/java/README.txt': '', 'target/nitpicker/keep': '' };

describe('runErrorProne', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('tries a modular project again on the class path once, and a plain one only once', () => {
    const modular = contextFor(MODULAR, UNREADABLE);
    const plain = contextFor(
      { 'src/main/java/demo/A.java': 'package demo; class A {}' },
      UNREADABLE,
    );

    expect(() => {
      runErrorProne(modular.context);
    }).toThrow(/could not read the version/u);
    expect(() => {
      runErrorProne(plain.context);
    }).toThrow(/could not read the version/u);
    expect(plain.probes).toHaveLength(1);
    expect(modular.probes).toHaveLength(2 * plain.probes.length);
  });

  it('writes an empty report for a module without Java sources, and looks for no JDK', () => {
    const { context, probes } = contextFor(NO_SOURCES, UNREADABLE);

    runErrorProne(context);

    expect(probes).toEqual([]);
    expect(readFileSync(path.join(context.reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });

  it('skips a modular project without trying again when no JDK fits', () => {
    const { context, probes } = contextFor(
      { ...MODULAR, 'project-jdk/bin/java': '', 'installed-jdk/bin/java': '' },
      'openjdk version "11.0.2" 2019-01-15',
    );
    const projectJdk = path.join(context.module.basedir, 'project-jdk');
    const installedJdk = path.join(context.module.basedir, 'installed-jdk');
    vi.stubEnv('JAVA_HOME', projectJdk);

    runErrorProne({
      ...context,
      environment: { ...context.environment, JAVA_HOME_11_X64: installedJdk },
    });

    const projectJava = path.join(projectJdk, 'bin', 'java');
    expect(probes.filter((command) => command === projectJava)).toEqual([projectJava]);
    expect(probes).toContain(path.join(installedJdk, 'bin', 'java'));
    expect(existsSync(path.join(context.reportDir, 'errorprone-skipped.txt'))).toBe(true);
    expect(readFileSync(path.join(context.reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });
});

describe('runnerFlags', () => {
  it('runs a worker per tool slot on the memory of two slots, until half a minute before the limit', () => {
    expect(runnerFlags(600_000, { slots: 4, now: NOW })).toEqual([
      '-Dnitpicker.errorprone.workers=4',
      '-XX:MaxRAMPercentage=37.5',
      '-XX:GCTimeRatio=4',
      '-Dnitpicker.errorprone.deadline=1570000',
    ]);
  });

  it.each([[0], [30_000], [Number.POSITIVE_INFINITY]])(
    'leaves the deadline out for a limit of %d ms',
    (timeoutMs) => {
      expect(runnerFlags(timeoutMs, { slots: 1, now: NOW })).toEqual([
        '-Dnitpicker.errorprone.workers=1',
        '-XX:MaxRAMPercentage=75.0',
        '-XX:GCTimeRatio=4',
      ]);
    },
  );
});

describe('processorOutput', () => {
  const work = path.resolve('work');
  const basedir = path.join(work, 'app');
  const module = { basedir, outputDirectory: path.join(basedir, 'target', 'classes') };

  it("takes the compiler plugin's folders, relative ones from the module folder", () => {
    const compiler = {
      generatedSources: path.join(work, 'gen'),
      test: { compilerArgs: [], ...LEVEL, generatedSources: 'gen-tests' },
    };

    expect(processorOutput(module, compiler, 'main')).toBe(compiler.generatedSources);
    expect(processorOutput(module, compiler, 'test')).toBe(path.join(basedir, 'gen-tests'));
  });

  it("falls back to Maven's default folders next to the class folder", () => {
    expect(processorOutput(module, { test: undefined }, 'main')).toBe(
      path.join(basedir, 'target', 'generated-sources', 'annotations'),
    );
    expect(processorOutput(module, { test: undefined }, 'test')).toBe(
      path.join(basedir, 'target', 'generated-test-sources', 'test-annotations'),
    );
  });
});

describe('processorPath', () => {
  const classpath = ['/m2/lombok.jar', '/m2/error_prone_core.jar', '/m2/nullaway-0.12.jar'];
  const lombok = { proc: undefined, processorPaths: ['org.projectlombok:lombok:1.18.30'] };

  it('takes the class path, less Error Prone and NullAway, when the pom names no processors', () => {
    const compiler = { proc: undefined, processorPaths: undefined };

    expect(processorPath(classpath, compiler, {})).toEqual(['/m2/lombok.jar']);
    expect(processorPath(classpath, { ...compiler, proc: 'none' }, {})).toEqual([]);
  });

  it('takes the processors the pom names once they are resolved, and none before', () => {
    const { name } = defined(processorTool(lombok));
    const resolved = ['/m2/lombok-1.18.30.jar'];

    expect(processorPath(classpath, lombok, { [name]: resolved })).toEqual(resolved);
    expect(processorPath(classpath, lombok, {})).toEqual([]);
  });

  it('takes no processor when the pom names an empty list', () => {
    expect(processorPath(classpath, { ...lombok, processorPaths: [] }, {})).toEqual([]);
  });
});
