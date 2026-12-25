import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { collectJavaFindings } from '../../adapters/java-diff.mts';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';
import { startGradleIndex } from './gradle-index.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const projectWith = useTempProjects('nitpicker-build-index-e2e-');

const LIB = 'package demo;\npublic class Lib { public int value() { return 1; } }\n';
const LIB_TEST = 'package demo;\nclass LibTest { int t() { return new Lib().value(); } }\n';
const APP =
  'package app;\nimport demo.Lib;\npublic class App { public int run() { return new Lib().value(); } }\n';
const BROKEN = 'package broken;\npublic class Broken { int x = missing; }\n';

const SOURCES = {
  'lib/src/main/java/demo/Lib.java': LIB,
  'lib/src/test/java/demo/LibTest.java': LIB_TEST,
  'app/src/main/java/app/App.java': APP,
};

function modulesOf(report: string) {
  return listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'modules')).map((module) => ({
    id: fieldOf(module, 'id'),
    unknown: fieldOf(module, 'unknown'),
  }));
}

function gradleIndex(root: string) {
  const reports = path.join(root, 'reports');
  spawnSync(
    gradle,
    [
      '--console=plain',
      '--quiet',
      '--continue',
      `-Pnitpicker.reportDir=${reports}`,
      '-I',
      INIT_SCRIPT,
      'nitpickerIndex',
    ],
    { cwd: root, encoding: 'utf8', timeout: 180_000 },
  );
  startGradleIndex(reports, process.env)();
  return modulesOf(path.join(reports, 'build-index.json'));
}

function pom(artifact: string, body: string): string {
  return `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent><groupId>demo</groupId><artifactId>demo</artifactId><version>1</version></parent>
  <artifactId>${artifact}</artifactId>${body}
</project>\n`;
}

const NEEDS_LIB =
  '<dependencies><dependency><groupId>demo</groupId><artifactId>lib</artifactId>' +
  '<version>1</version></dependency></dependencies>';

const UNRESOLVABLE =
  '<dependency><groupId>demo</groupId><artifactId>nowhere</artifactId>' +
  '<version>1</version></dependency></dependencies>';

function mavenProject(modules: readonly string[]) {
  return {
    ...SOURCES,
    'pom.xml': `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>demo</groupId><artifactId>demo</artifactId><version>1</version><packaging>pom</packaging>
  <properties>
    <maven.compiler.release>17</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <modules>${modules.map((module) => `<module>${module}</module>`).join('')}</modules>
</project>\n`,
    'lib/pom.xml': pom('lib', ''),
    'app/pom.xml': pom('app', NEEDS_LIB),
  };
}

const LOOPS = {
  'lib/src/main/java/demo/RateClient.java':
    'package demo;\npublic class RateClient {\n' +
    '    public int findRate(int id) { return id * 2; }\n}\n',
  'lib/src/main/java/demo/QuoteClient.java':
    'package demo;\npublic class QuoteClient {\n' +
    '    public int findQuote(int id) { return id * 2; }\n}\n',
  'app/src/main/java/app/Rates.java':
    'package app;\nimport demo.RateClient;\npublic class Rates {\n' +
    '    public int sum(RateClient client, int[] ids) {\n        int total = 0;\n' +
    '        for (int id : ids) { total += client.findRate(id); }\n        return total;\n    }\n}\n',
  'app/src/main/java/app/Quotes.java':
    'package app;\nimport demo.QuoteClient;\npublic class Quotes {\n' +
    '    public int sum(QuoteClient client, int[] ids) {\n        int total = 0;\n' +
    '        for (int id : ids) { total += client.findQuote(id); }\n        return total;\n    }\n}\n',
  'remote/src/main/java/remote/HttpQuoteClient.java':
    'package remote;\npublic class HttpQuoteClient extends demo.QuoteClient {\n' +
    '    @Override public int findQuote(int id) { return -id; }\n}\n',
};

function loopFiles(root: string, options: object) {
  return collectJavaFindings(root, { ...options, policy: { quick: true } })
    .filter(({ rule }) => rule === 'IoCallInLoop')
    .map(({ path: file }) => file);
}

describe.skipIf(!enabled)('the build index of a Gradle build', () => {
  it.each([
    ['every module whole', [], []],
    [
      'a module that failed to compile as missing',
      ['broken'],
      [{ id: ':lib', unknown: 'module :broken is not in the index' }],
    ],
  ])(
    'shows %s',
    (_name, extra, blinded) => {
      const root = projectWith({
        ...SOURCES,
        'settings.gradle': `include ${['lib', 'app', ...extra].map((name) => `'${name}'`).join(', ')}\n`,
        'build.gradle':
          "subprojects { apply plugin: 'java' }\n" +
          `[${['app', ...extra].map((name) => `':${name}'`).join(', ')}].each { name ->\n` +
          "    project(name) { dependencies { implementation project(':lib') } }\n}\n",
        ...(extra.length === 0 ? {} : { 'broken/src/main/java/broken/Broken.java': BROKEN }),
      });
      expect(gradleIndex(root)).toEqual(
        ['app', 'lib'].map((name) => ({
          id: `:${name}`,
          unknown: blinded.find((module) => module.id === `:${name}`)?.unknown ?? null,
        })),
      );
    },
    180_000,
  );
});

describe.skipIf(!enabled)('the build index of a whole Gradle run', () => {
  const settings = "include 'lib', 'app'\n";
  const build = (app: string) =>
    "subprojects { apply plugin: 'java'; repositories { mavenCentral() } }\n" +
    `project(':app') { ${app} }\n`;

  function answersOf(files: Readonly<Record<string, string>>) {
    const root = projectWith(files);
    const reports = path.join(root, 'reports');

    collectJavaFindings(root, { gradle, reportDirectory: reports, policy: { quick: true } });

    const app = readFileSync(path.join(reports, 'module-app/index-module.json'), 'utf8');
    expect(fieldOf(listOf(fieldOf(parseJson(app), 'sets'))[0], 'sources')).toContain(
      path.join(realpathSync(root), 'app/src/main/java'),
    );
    return modulesOf(path.join(reports, 'build-index.json'));
  }

  const whole = [
    { id: ':app', unknown: null },
    { id: ':lib', unknown: null },
  ];

  it('builds it after the run, also with sources that are resources too', () => {
    expect(
      answersOf({
        ...SOURCES,
        'settings.gradle': settings,
        'build.gradle': build(
          "sourceSets.main.resources.srcDir 'src/main/java'\n" +
            "    dependencies { implementation project(':lib') }",
        ),
      }),
    ).toEqual(whole);
  }, 180_000);

  it('drops ThreadLocalUsage only for a class that another module makes in initializers', () => {
    const local =
      'private final ThreadLocal<java.util.List<String>> context = new ThreadLocal<>();';
    const registry =
      'package app;\npublic class App {\n' +
      '    public static final demo.Once ONCE = new demo.Once();\n' +
      '    public demo.Each each() { return new demo.Each(); }\n}\n';
    const root = projectWith({
      'lib/src/main/java/demo/Once.java': `package demo;\npublic class Once {\n    ${local}\n}\n`,
      'lib/src/main/java/demo/Each.java': `package demo;\npublic class Each {\n    ${local}\n}\n`,
      'app/src/main/java/app/App.java': registry,
      'settings.gradle': settings,
      'build.gradle': build("dependencies { implementation project(':lib') }"),
    });

    const findings = collectJavaFindings(root, { gradle, policy: { quick: true } });

    expect(
      findings.filter(({ rule }) => rule === 'ThreadLocalUsage').map(({ path: file }) => file),
    ).toEqual(['lib/src/main/java/demo/Each.java']);
  }, 180_000);

  it('drops IoCallInLoop for an in-memory client of another module that no module overrides', () => {
    const needsLib = "dependencies { implementation project(':lib') }";
    const root = projectWith({
      ...LOOPS,
      'settings.gradle': "include 'lib', 'app', 'remote'\n",
      'build.gradle': `${build(needsLib)}project(':remote') { ${needsLib} }\n`,
    });

    expect(loopFiles(root, { gradle })).toEqual(['app/src/main/java/app/Quotes.java']);
  }, 180_000);

  it('knows that a module needs another whose classes it takes as files', () => {
    const root = projectWith({
      ...SOURCES,
      'app/src/main/java/app/App.java': BROKEN.replace('package broken', 'package app').replace(
        'Broken',
        'App',
      ),
      'settings.gradle': settings,
      'build.gradle': build(
        "evaluationDependsOn(':lib')\n" +
          "    dependencies { implementation project(':lib').sourceSets.main.output }",
      ),
    });

    expect(gradleIndex(root)).toEqual([{ id: ':lib', unknown: 'module :app is not in the index' }]);
  }, 180_000);

  it('does not call a module whole when one of its source sets was not compiled', () => {
    const root = projectWith({
      ...SOURCES,
      'app/src/smoke/java/app/Smoke.java': 'package app;\nclass Smoke {}\n',
      'settings.gradle': settings,
      'build.gradle': build(
        "sourceSets { smoke }\n    dependencies { implementation project(':lib') }",
      ),
    });

    expect(gradleIndex(root)).toEqual([
      { id: ':app', unknown: 'module :app is not whole' },
      { id: ':lib', unknown: 'module :app is not whole' },
    ]);
  }, 180_000);
});

describe.skipIf(!enabled)('the build index of a Maven build', () => {
  it('drops IoCallInLoop for an in-memory client of another module that no module overrides', () => {
    const {
      'pom.xml': parent,
      'lib/pom.xml': lib,
      'app/pom.xml': app,
    } = mavenProject(['lib', 'app', 'remote']);
    const poms = { 'pom.xml': parent, 'lib/pom.xml': lib, 'app/pom.xml': app };
    const root = projectWith({ ...LOOPS, ...poms, 'remote/pom.xml': pom('remote', NEEDS_LIB) });

    expect(loopFiles(root, { maven })).toEqual(['app/src/main/java/app/Quotes.java']);
  }, 180_000);

  it.each([
    ['every module whole', [], null],
    [
      'a module that Maven could not build as missing',
      ['broken'],
      'module broken is not in the index',
    ],
  ])(
    'shows %s',
    (_name, extra, unknownLib) => {
      const root = projectWith({
        ...mavenProject(['lib', 'app', ...extra]),
        ...(extra.length === 0
          ? {}
          : {
              'broken/pom.xml': pom('broken', NEEDS_LIB.replace('</dependencies>', UNRESOLVABLE)),
              'broken/src/main/java/broken/Broken.java': BROKEN,
            }),
      });

      collectJavaFindings(root, { maven, policy: { quick: true } });

      expect(modulesOf(path.join(root, 'target/nitpicker/build-index.json'))).toEqual([
        { id: 'app', unknown: null },
        { id: 'lib', unknown: unknownLib },
      ]);
    },
    180_000,
  );
});
