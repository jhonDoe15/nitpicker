import { chmodSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import { javaCommand } from '../maven-command.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { runJdeps, runStructure } from './module-metrics.mts';

const projectWith = useTempProjects('nitpicker-module-metrics-');

const oldJava = () =>
  spawnResult({ stderr: 'openjdk version "17.0.9" 2023-10-17', stdout: '', status: 0 });

function moduleProject(compiler: Readonly<Record<string, string>> = {}) {
  const root = projectWith({ 'src/main/java/A.java': 'class A {}\n', 'reports/keep': '' });
  const module = {
    coordinates: 'g:a:1',
    packaging: 'jar',
    basedir: root,
    buildDirectory: path.join(root, 'target'),
    sourceRoots: [path.join(root, 'src/main/java')],
    compiler,
  };
  return { root, module, reportDir: path.join(root, 'reports') };
}

describe('runStructure', () => {
  it('lets the engine write the reports and starts no JDK tool', () => {
    const { root, module, reportDir } = moduleProject();
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '#!/bin/sh\nprintf "[]\n" > "$3"\nprintf "{}\n" > "$5"\n');
    chmodSync(binary, 0o755);

    runStructure({
      module,
      reportDir,
      configs: {},
      environment: { NITPICKER_ENGINE: binary },
    });

    expect(readdirSync(reportDir).sort()).toEqual([
      'classes.json',
      'keep',
      'structure-engine-log.txt',
      'structure.json',
    ]);
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'classes.json'), 'utf8')).toBe('{}\n');
  });

  it('writes empty reports and starts nothing for a module without Java files', () => {
    const { root, module, reportDir } = moduleProject();
    rmSync(path.join(root, 'src/main/java/A.java'));

    runStructure({
      module,
      reportDir,
      configs: {},
      environment: { NITPICKER_ENGINE: '/no/such/engine' },
      spawn: () => {
        throw new Error('no JDK tool starts');
      },
    });

    expect(
      ['structure.json', 'classes.json'].map((name) =>
        readFileSync(path.join(reportDir, name), 'utf8'),
      ),
    ).toEqual(['[]', '{"files":{},"classes":[]}']);
  });

  it('writes empty reports and a notice, and starts no JDK tool, with the engine off', () => {
    const { module, reportDir } = moduleProject();

    runStructure({
      module,
      reportDir,
      configs: {},
      environment: { NITPICKER_ENGINE: 'off' },
      spawn: () => {
        throw new Error('no JDK tool starts');
      },
    });

    expect(readdirSync(reportDir).sort()).toEqual([
      'classes.json',
      'engine-notice-structure.json',
      'keep',
      'structure-engine-log.txt',
      'structure.json',
    ]);
  });

  it('leaves a module the engine declines to StructureMetrics, and skips it when no JDK reads the sources', () => {
    const { root, module, reportDir } = moduleProject({ release: '25' });
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '#!/bin/sh\necho "symbolic link a" >&2\nexit 3\n');
    chmodSync(binary, 0o755);

    runStructure({
      module,
      reportDir,
      configs: {},
      environment: { NITPICKER_ENGINE: binary },
      spawn: oldJava,
    });

    expect(readdirSync(reportDir).sort()).toEqual([
      'keep',
      'structure-engine-log.txt',
      'structure-skipped.txt',
    ]);
    expect(readFileSync(path.join(reportDir, 'structure-skipped.txt'), 'utf8')).toBe(
      'its sources are Java 25, and the structure metrics parse them with the javac of the JVM ' +
        `they run on, which is JDK 17 (${javaCommand('java')}). nitpicker found no JDK 25 or newer ` +
        'in JAVA_HOME, the JAVA_HOME_<N>_X64 variables, ~/.m2/toolchains.xml, SDKMAN, /usr/lib/jvm ' +
        'or /Library/Java/JavaVirtualMachines. Install one there\n',
    );
  });
});

describe('runJdeps', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('splits the edges by the class folders of a Maven module', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const root = projectWith({
      'classes/A.class': '',
      'tests/ATest.class': '',
      'reports/keep': '',
    });
    const module = {
      ...moduleProject().module,
      outputDirectory: path.join(root, 'classes'),
      testOutputDirectory: path.join(root, 'tests'),
      testSourceRoots: [],
      resourceRoots: [],
      outsideSourceRoots: [],
    };
    const reportDir = path.join(root, 'reports');
    const edges = ['   A -> java.lang.Object java.base\n', '   ATest -> A classes\n'];

    runJdeps({
      module,
      reportDir,
      spawn: (_command, _args, options) => {
        writeFileSync(textOf(fieldOf(options, 'stdoutFile')), edges.join(''));
        return spawnResult({ status: 0, stdout: '', stderr: '' });
      },
    });

    expect(
      ['jdeps.txt', 'jdeps-test.txt'].map((name) =>
        readFileSync(path.join(reportDir, name), 'utf8'),
      ),
    ).toEqual(edges);
  });
});
