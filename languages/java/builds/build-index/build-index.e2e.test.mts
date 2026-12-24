import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { collectJavaFindings } from '../../adapters/java-diff.mts';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';
import { indexGradleBuild } from './gradle-index.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineOn = findEngine(process.env) !== undefined;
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

describe.skipIf(!enabled || !engineOn)('the build index of a Gradle build', () => {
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
      indexGradleBuild(reports, process.env);

      expect(modulesOf(path.join(reports, 'build-index.json'))).toEqual(
        ['app', 'lib'].map((name) => ({
          id: `:${name}`,
          unknown: blinded.find((module) => module.id === `:${name}`)?.unknown ?? null,
        })),
      );
    },
    240_000,
  );
});

describe.skipIf(!enabled || !engineOn)('the build index of a Maven build', () => {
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
    300_000,
  );
});
