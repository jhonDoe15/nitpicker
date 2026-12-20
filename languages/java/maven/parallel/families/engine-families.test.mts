import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { engineFamilyCalls, fakeEngine } from '../../../builds/test-support/fake-module-engine.mts';
import { runEngineFamilies } from './engine-families.mts';
import { javaCommand } from '../../maven-command.mts';

const projectWith = useTempProjects('nitpicker-engine-families-');
const VERSION = '13.5.0';
const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '  <module name="TreeWalker">',
  '    <module name="GoogleNonConstantFieldName"/>',
  '    <module name="MethodName"><property name="format" value="^[a-z]$"/></module>',
  '    <module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '  </module>',
  '</module>',
].join('\n');

function moduleProject(files: Readonly<Record<string, string>> = {}) {
  const basedir = projectWith({
    'src/main/java/A.java': 'class A {}\n',
    'src/main/java/B.java': 'class B {}\n',
    'report/keep': '',
    ...files,
  });
  const jar = path.join(basedir, `checkstyle-${VERSION}.jar`);
  writeFileSync(jar, zipOf({ 'google_checks.xml': GOOGLE_CHECKS }));
  const module = {
    coordinates: 'g:a:1',
    packaging: 'jar',
    basedir,
    buildDirectory: path.join(basedir, 'target'),
    outputDirectory: path.join(basedir, 'target/classes'),
    testOutputDirectory: path.join(basedir, 'target/test-classes'),
    sourceRoots: [path.join(basedir, 'src/main/java')],
    testSourceRoots: [path.join(basedir, 'src/test/java')],
    compiler: {},
  };
  return { basedir, module, jar, reportDir: path.join(basedir, 'report') };
}

describe('runEngineFamilies', () => {
  it('sends the engine calls of structure, CPD and Checkstyle to one java-module process', () => {
    const { basedir, module, jar, reportDir } = moduleProject();
    const { binary, log } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };

    runEngineFamilies({
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module },
    });

    expect(engineFamilyCalls(log)).toStrictEqual([['java-structure', 'cpd', 'java']]);
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
    expect(readFileSync(path.join(reportDir, 'structure-engine-log.txt'), 'utf8')).toBe(
      'the engine wrote these reports\n',
    );
    expect(readFileSync(path.join(reportDir, 'checkstyle.xml'), 'utf8')).toContain(
      path.join(basedir, 'src/main/java/A.java'),
    );
    expect(existsSync(path.join(reportDir, 'checkstyle-test.xml'))).toBe(false);
  });

  it('runs Error Prone among the families: an empty report without Java sources', () => {
    const { basedir, module, jar, reportDir } = moduleProject();
    const { binary, log } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };
    const classpaths = { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] };
    const sourceless = { ...module, sourceRoots: [path.join(basedir, 'report')] };

    runEngineFamilies({
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module },
      errorProne: { ...base, module: sourceless, tools: { errorprone: [] }, classpaths },
    });

    expect(engineFamilyCalls(log)).toStrictEqual([['java-structure', 'cpd', 'java']]);
    expect(readFileSync(path.join(reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });

  it('hands an injected spawn to every family', () => {
    const { basedir, module, jar, reportDir } = moduleProject();
    const { binary } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };
    const spawn = vi.fn();

    runEngineFamilies({
      spawn,
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module },
    });

    expect(readFileSync(path.join(reportDir, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
    expect(spawn).toHaveBeenCalledTimes(0);
  });

  it('runs the test Checkstyle pass after the main one, and the Spring rules beside the process', () => {
    const { basedir, module, jar, reportDir } = moduleProject({
      'src/test/java/T.java': 'class T {}\n',
    });
    const { binary, log } = fakeEngine(basedir);
    const javaHome = path.dirname(path.dirname(realpathSync(javaCommand('java'))));
    const environment = {
      NITPICKER_ENGINE: binary,
      PATH: process.env['PATH'],
      JAVA_HOME: javaHome,
    };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };

    runEngineFamilies({
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module, springArch: true },
    });

    expect(
      engineFamilyCalls(log)
        .map((families) => families.join(','))
        .toSorted(),
    ).toStrictEqual(['--rules', 'java-structure,cpd,java', 'spring-arch']);
    expect(readFileSync(path.join(reportDir, 'spring-arch.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'checkstyle-test.xml'), 'utf8')).toContain(
      path.join(basedir, 'src/test/java/T.java'),
    );
  });

  it('fails once every family ran, with the first failure', () => {
    const { basedir, module, reportDir } = moduleProject();
    const { binary } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: {}, configs: {}, environment };

    expect(() => {
      runEngineFamilies({
        structure: base,
        checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
        checks: { ...base, coverageModule: module },
      });
    }).toThrow('could not read google_checks.xml');
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
  });
});
