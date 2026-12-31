import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn, SpawnResult } from '../../adapters/typed/java-values.mts';
import { mavenModule } from '../test-support/maven-module.mts';
import { cpSync, mkdirSync, mkdtempSync, readdirSync, realpathSync } from 'node:fs';
import { rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { runMavenPreset } from '../maven-build.mts';
import { toolDependencies } from '../maven-tools.mts';
import { withoutTestTools } from './maven-quick.mts';
import { buildGoals, readTestRuns, runCoverageTools } from './maven-test-phase.mts';

const COMPILED_AT = 4_000_000_000;
const roots: string[] = [];
const pinned = readPinnedTools();

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function effectivePom(root: string) {
  return `<?xml version="1.0"?>
<project>
  <groupId>demo</groupId>
  <artifactId>shop</artifactId>
  <build>
    <sourceDirectory>${root}/src/main/java</sourceDirectory>
    <testSourceDirectory>${root}/src/test/java</testSourceDirectory>
  </build>
</project>
`;
}

function testSources(root: string, text: string) {
  const directory = path.join(root, 'src/test/java/shop');
  mkdirSync(directory, { recursive: true });
  writeFileSync(path.join(directory, 'ShopTest.java'), text);
  return path.join(root, 'src/test/java');
}

function projectWithFakeMaven({ timesOut = false, archunit = true } = {}) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-quick-')));
  roots.push(root);
  testSources(
    root,
    archunit ? 'import com.tngtech.archunit.core.domain.JavaClasses;' : 'class ShopTest {}',
  );
  writeFileSync(
    path.join(root, 'pom.xml'),
    '<project><groupId>demo</groupId><artifactId>shop</artifactId></project>',
  );
  const buildCalls: (readonly string[])[] = [];
  const buildOptions: (string | undefined)[] = [];
  function spawn(
    _command: string,
    args: readonly string[],
    { env }: Parameters<JavaSpawn>[2],
  ): SpawnResult {
    const output = args.find((argument: string) => argument.startsWith('-Doutput='));
    if (output !== undefined) {
      writeFileSync(output.slice('-Doutput='.length), effectivePom(root));
      return { status: 0, stdout: '', stderr: '' };
    }
    buildCalls.push(args);
    buildOptions.push(env?.['MAVEN_OPTS']);
    if (timesOut && buildCalls.length === 1) {
      const error = Object.assign(new Error('spawnSync mvn ETIMEDOUT'), { code: 'ETIMEDOUT' });
      return spawnResult({ error });
    }
    return { status: 1, stdout: '', stderr: '[ERROR] stop after the build goals' };
  }
  return { root, spawn, buildCalls, buildOptions };
}

function buildArguments(quick: boolean, project = {}) {
  const { root, spawn, buildCalls } = projectWithFakeMaven(project);

  expect(() =>
    runMavenPreset(root, { maven: 'mvn', spawn, policy: quick ? { quick } : {} }),
  ).toThrow('stop after the build goals');
  return buildCalls[0] ?? [];
}

describe('a full Maven build that times out', () => {
  const archunitOnly = (args: readonly string[]) =>
    args.filter((argument: string) => argument.startsWith('-Dtest='));

  it('runs again with only the ArchUnit test classes, so the other checks can run', () => {
    const { root, spawn, buildCalls } = projectWithFakeMaven({ timesOut: true });

    expect(() => runMavenPreset(root, { maven: 'mvn', spawn, policy: {} })).toThrow(
      'stop after the build goals',
    );
    expect(buildCalls.map(archunitOnly)).toEqual([
      [],
      ['-Dtest=**/*ArchTest,**/*ArchitectureTest'],
    ]);
  });

  it('stays a failure in a quick run, which has nothing left to skip', () => {
    const { root, spawn, buildCalls } = projectWithFakeMaven({ timesOut: true });

    expect(() => runMavenPreset(root, { maven: 'mvn', spawn, policy: { quick: true } })).toThrow(
      'Maven did not finish',
    );
    expect(buildCalls).toHaveLength(1);
  });
});

describe('the Maven build in a quick run', () => {
  it('skips the compile when the project itself holds a proven one', () => {
    const { root, spawn, buildCalls } = projectWithFakeMaven({ archunit: false });
    const live = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-live-')));
    roots.push(live);
    cpSync(root, live, { recursive: true });
    const source = path.join(live, 'src/test/java/shop/ShopTest.java');
    const status = path.join(live, 'target/maven-status/maven-compiler-plugin/testCompile');
    const lists = path.join(status, 'default-testCompile');
    mkdirSync(path.join(live, 'target/test-classes/shop'), { recursive: true });
    mkdirSync(lists, { recursive: true });
    for (const [file, text] of [
      [path.join(live, 'target/test-classes/shop/ShopTest.class'), 'class'],
      [path.join(lists, 'inputFiles.lst'), `${source}\n`],
      [path.join(lists, 'createdFiles.lst'), 'shop/ShopTest.class\n'],
    ] as const) {
      writeFileSync(file, text);
      utimesSync(file, COMPILED_AT, COMPILED_AT);
    }
    const policy = { quick: true as const, liveRoot: live };

    expect(() => runMavenPreset(root, { maven: 'mvn', spawn, policy })).toThrow(
      'stop after the build goals',
    );
    expect(buildCalls[0]?.filter((argument) => /^-Dmaven\.\w+\.skip=/u.test(argument))).toEqual([
      '-Dmaven.main.skip=true',
      '-Dmaven.test.skip=true',
    ]);
  });

  it.each([
    { where: 'the folder it builds', live: (root: string) => root },
    { where: 'a folder without a compile', live: (root: string) => path.join(root, 'src') },
  ])('compiles as before when the project itself is $where', ({ live }) => {
    const { root, spawn, buildCalls } = projectWithFakeMaven();
    const policy = { quick: true as const, liveRoot: live(root) };

    expect(() => runMavenPreset(root, { maven: 'mvn', spawn, policy })).toThrow(
      'stop after the build goals',
    );
    expect(buildCalls.flat().filter((argument) => /^-Dmaven\.\w+\.skip=/u.test(argument))).toEqual([
      '-Dmaven.test.skip=false',
    ]);
  });

  it('runs only the ArchUnit test classes, without the JaCoCo agent', () => {
    const args = buildArguments(true);

    expect(args.filter((argument: string) => ['test-compile', 'test'].includes(argument))).toEqual([
      'test',
    ]);
    expect(args.filter((argument: string) => argument.startsWith('-Dtest='))).toEqual([
      '-Dtest=**/*ArchTest,**/*ArchitectureTest',
    ]);
    expect(args.some((argument: string) => argument.includes('jacoco'))).toBe(false);
    expect(args.some((argument: string) => argument.includes('dependency-plugin'))).toBe(true);
  });

  it.each([
    { mode: 'the fast compiler alone, before the options of the project,', quick: true },
    { mode: 'only the options of the project', quick: false },
  ])('compiles with $mode when quick is $quick', ({ quick }) => {
    vi.stubEnv('MAVEN_OPTS', '-Xmx1g');
    const { root, spawn, buildOptions } = projectWithFakeMaven();

    expect(() =>
      runMavenPreset(root, { maven: 'mvn', spawn, policy: quick ? { quick } : {} }),
    ).toThrow('stop after the build goals');
    expect(buildOptions).toEqual([
      quick ? '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m -Xmx1g' : '-Xmx1g',
    ]);
  });

  it('runs the tests under the JaCoCo agent in a full run', () => {
    const args = buildArguments(false);

    expect(args.filter((argument: string) => ['test-compile', 'test'].includes(argument))).toEqual([
      'test',
    ]);
    expect(args.some((argument: string) => argument.includes('jacoco-maven-plugin'))).toBe(true);
  });

  it('skips the tests when no test source uses ArchUnit, since a project may fail a run of no tests', () => {
    const args = buildArguments(true, { archunit: false });

    expect(
      args.filter(
        (argument: string) => argument === 'test' || /^-D(?:test|skipTests)\b/u.test(argument),
      ),
    ).toEqual(['test', '-DskipTests']);
  });

  it('plans the goals from the run mode', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-goals-'));
    roots.push(root);
    const testSourceRoots = [testSources(root, 'import com.tngtech.archunit.junit.ArchTest;')];

    expect(
      buildGoals({
        quick: true,
        pinned,
        modules: [
          mavenModule({
            archunitIncludes: '**/*Rules.class, **/*ArchTest.class',
            testSourceRoots,
          }),
          mavenModule(),
        ],
      }),
    ).toEqual([
      'test',
      '-Dtest=**/*Rules,**/*ArchTest,**/*ArchitectureTest',
      '-Dsurefire.failIfNoSpecifiedTests=false',
      '-DfailIfNoSpecifiedTests=false',
      '-DfailIfNoTests=false',
    ]);
    expect(buildGoals({ quick: false, pinned, modules: [mavenModule()] })).toEqual([
      `org.jacoco:jacoco-maven-plugin:${String(pinned['jacoco'])}:prepare-agent`,
      `-Djacoco.destFile=\${project.build.directory}/nitpicker-jacoco.exec`,
      'test',
    ]);
  });

  it('runs the JaCoCo agent at the version every module binds, and stops when modules disagree', () => {
    const own = (jacocoAgentVersion: string, artifact: string) =>
      mavenModule({ coordinates: `demo:${artifact}`, jacocoAgentVersion });

    expect(
      buildGoals({
        quick: false,
        pinned,
        modules: [mavenModule(), own('0.8.12', 'a'), own('0.8.12', 'b')],
      })[0],
    ).toBe('org.jacoco:jacoco-maven-plugin:0.8.12:prepare-agent');
    expect(() =>
      buildGoals({ quick: false, pinned, modules: [own('0.8.12', 'a'), own('0.8.11', 'b')] }),
    ).toThrow(
      'The Maven modules bind different JaCoCo agent versions (demo:a 0.8.12, demo:b 0.8.11). A ' +
        "test JVM can hold one JaCoCo agent version, and nitpicker runs the project's own: set one " +
        'jacoco-maven-plugin version for every module',
    );
  });

  it('resolves no coverage, mutation or JUnit launcher tools', () => {
    const all = toolDependencies(pinned, ['1.11.4'], []);

    expect(Object.keys(withoutTestTools(all))).toEqual([
      'pmd',
      'forbiddenapis',
      'spotbugs',
      'spotbugsPlugins',
      'checkstyle',
      'errorprone',
    ]);
    expect(Object.keys(all)).toEqual([
      'pmd',
      'forbiddenapis',
      'spotbugs',
      'spotbugsPlugins',
      'checkstyle',
      'errorprone',
      'jacoco',
      'pit',
      'pit-junit5',
      'pit-testng',
      'launcher-1.11.4',
    ]);
  });

  it('copies only the ArchUnit reports and reports that no other test ran', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-quick-results-')));
    roots.push(root);
    const surefireReports = path.join(root, 'target/surefire-reports');
    const reportDir = path.join(root, 'target/nitpicker');
    mkdirSync(surefireReports, { recursive: true });
    mkdirSync(path.join(root, 'target/test-classes'), { recursive: true });
    for (const suite of ['demo.ArchitectureTest', 'demo.StaleTest']) {
      writeFileSync(
        path.join(surefireReports, `TEST-${suite}.xml`),
        `<testsuite name="${suite}" tests="1" failures="0"><testcase name="t"/></testsuite>`,
      );
    }
    const module = {
      basedir: root,
      surefireReports,
      failsafeReports: surefireReports,
      testOutputDirectory: path.join(root, 'target/test-classes'),
    };

    const outcome = readTestRuns({
      retriesPass: false,
      testsSkipped: false,
      projectRoot: root,
      testRuntime: [],
      quick: true,
      module,
      reportDir,
      since: 0,
      isArchunit: (suite: string) => suite.endsWith('ArchitectureTest'),
    });

    expect(outcome).toEqual({ testsRan: false, failure: undefined });
    expect(readdirSync(path.join(reportDir, 'archunit'))).toEqual([
      'TEST-demo.ArchitectureTest.xml',
    ]);
  });
});

describe('a run without mutation testing', () => {
  it('writes the coverage report and starts no mutation run', () => {
    const reportDir = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-no-mutation-'));
    roots.push(reportDir);
    const spawn = () => {
      throw new Error('no tool may run');
    };

    runCoverageTools({
      mutationOff: true,
      mutationScope: undefined,
      spawn,
      module: mavenModule({ basedir: reportDir, coordinates: 'demo:app' }),
      reportDir,
      projectRoot: reportDir,
      classpaths: { testRuntime: [] },
      tools: {},
      configs: {},
      isArchunit: () => false,
      pitDeadline: undefined,
      since: 0,
      testsRan: true,
    });

    expect(readdirSync(reportDir).sort()).toEqual(['jacoco.xml']);
  });
});
