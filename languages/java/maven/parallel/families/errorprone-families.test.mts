import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { runSteps } from '../../../../../shared/engine/module/engine-steps.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../../adapters/typed/java-values.mts';
import { recordsOf } from '../../../builds/test-support/errorprone-layout.mts';
import { errorProneFamilies } from './errorprone-families.mts';

const projectWith = useTempProjects('nitpicker-errorprone-families-');
const REPORT_KEEP = 'target/nitpicker/keep';
const JDK_21 = 'openjdk version "21.0.2" 2024-01-16';
const SOURCES = {
  'src/main/java/demo/A.java': 'package demo; class A {}',
  'src/test/java/demo/ATest.java': 'package demo; class ATest {}',
  'jdk/bin/java': '',
  [REPORT_KEEP]: '',
};
const NO_SOURCES = { 'src/main/java/README.txt': '', [REPORT_KEEP]: '' };
const UNREADABLE_VERSION = /could not read the version/u;

function contextFor(files: Readonly<Record<string, string>>, version: string) {
  const basedir = projectWith(files);
  const spawn: JavaSpawn = () => spawnResult({ status: 0, stdout: '', stderr: version });
  vi.stubEnv('JAVA_HOME', path.join(basedir, 'jdk'));
  return {
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      sourceRoots: [path.join(basedir, 'src/main/java')],
      testSourceRoots: [path.join(basedir, 'src/test/java')],
      compiler: {},
    },
    reportDir: path.join(basedir, 'target/nitpicker'),
    tools: { errorprone: [] },
    classpaths: { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] },
    configs: {},
    spawn,
    environment: { PATH: '', NITPICKER_ENGINE: process.execPath },
  };
}

describe('errorProneFamilies', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('gives a family per source set when the engine reads the JDK', () => {
    const context = contextFor({ ...SOURCES, 'jdk/lib/modules': '' }, JDK_21);

    expect(errorProneFamilies(context)).toHaveLength(2);
  });

  it('gives one family for the whole module when the engine cannot read the JDK', () => {
    const context = contextFor(SOURCES, JDK_21);

    const families = errorProneFamilies(context);

    const plan = { reportDir: context.reportDir, argumentFiles: [], javaHome: '' };
    expect(families).toHaveLength(1);
    expect(recordsOf(plan).map(([, kind]) => kind)).toEqual(['whole', 'whole']);
  });

  it('gives one family that runs Error Prone whole when the JDK cannot be prepared', () => {
    const families = errorProneFamilies(contextFor(SOURCES, 'no version here'));

    expect(families).toHaveLength(1);
    expect(() => {
      for (const family of families) {
        runSteps(family);
      }
    }).toThrow(UNREADABLE_VERSION);
  });

  it('gives no family for a module without Java sources', () => {
    const context = contextFor(NO_SOURCES, JDK_21);

    expect(errorProneFamilies(context)).toEqual([]);
  });
});
