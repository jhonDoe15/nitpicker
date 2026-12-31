import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../../java-diff.mts';
import { projectCopies } from '../../test-support/views/gradle-9.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const USES_LIBRARY = "\ndependencies { implementation project(':lib') }\n";
const TESTED_JAR = `plugins { id 'java'; id 'jacoco' }
tasks.named('test') { doFirst { throw new GradleException('the project tests ran') } }
def slowTests = tasks.register('slowTests', Test) {
  dependsOn 'test'
  testClassesDirs = sourceSets.test.output.classesDirs
  classpath = sourceSets.test.runtimeClasspath
}
def testPages = tasks.register('testPages', TestReport) {
  dependsOn slowTests
  destinationDirectory = layout.buildDirectory.dir('test-pages')
}
tasks.named('jacocoTestCoverageVerification') { dependsOn 'test' }
tasks.named('check') { dependsOn testPages, 'jacocoTestCoverageVerification' }
tasks.named('jar') { dependsOn 'check' }
`;
const TESTS_WRITE_SOURCES = `plugins { id 'java' }
def written = layout.buildDirectory.dir('written')
tasks.named('test') {
  doLast {
    def file = written.get().file('demo/Written.java').asFile
    file.parentFile.mkdirs()
    file.text = 'package demo; public class Written {}'
  }
}
def exported = tasks.register('exportSources', Copy) {
  dependsOn 'check'
  from written
  into layout.buildDirectory.dir('exported')
}
configurations { sources }
artifacts { sources(layout.buildDirectory.dir('exported')) { builtBy exported } }
`;
const ZIPS_SOURCES = TESTS_WRITE_SOURCES.replace(
  /def exported[^]*/u,
  `tasks.named('test') { outputs.dir(written) }
def exported = tasks.register('exportSources', Zip) {
  from tasks.named('test')
  include '**/*.java'
  destinationDirectory = layout.buildDirectory.dir('exported')
}
configurations { sources }
artifacts { sources(exported) }
`,
);
const FINALIZED = `plugins { id 'java' }
def written = layout.buildDirectory.file('count.txt')
def count = tasks.register('count') { doLast { println written.get().asFile.text } }
tasks.named('test') {
  doLast { written.get().asFile.text = '1' }
  finalizedBy count
}
tasks.named('jar') { dependsOn 'check' }
`;
const READS_COVERAGE = `plugins { id 'java'; id 'jacoco' }
tasks.named('test') {
  def data = file("$buildDir/jacoco/test.exec")
  doLast { data.parentFile.mkdirs(); data.bytes = [] as byte[] }
}
tasks.named('jacocoTestReport') { dependsOn 'test'; reports.xml.required = true }
def summary = tasks.register('coverageSummary') {
  def xml = tasks.named('jacocoTestReport').get().reports.xml.outputLocation
  dependsOn 'jacocoTestReport'
  doLast { println xml.get().asFile.text.length() }
}
tasks.named('check') { dependsOn summary }
tasks.named('jar') { dependsOn 'check' }
`;
const READS_SOURCES = `
configurations { written }
dependencies { written project(path: ':lib', configuration: 'sources') }
def copied = tasks.register('copyWritten', Sync) {
  from { configurations.written.collect { it.name.endsWith('.zip') ? zipTree(it) : it } }
  dependsOn configurations.written
  into layout.buildDirectory.dir('generated-written')
}
sourceSets.main.java.srcDir(copied)
`;

function withLibrary(build: string, rootBuild: string, user: string): string {
  const root = projects.copy('nitpicker-project-tests-');
  const library = path.join(root, 'lib');
  mkdirSync(path.join(library, 'src/main/java/demo'), { recursive: true });
  mkdirSync(path.join(library, 'src/test/java/demo'), { recursive: true });
  writeFileSync(path.join(library, 'build.gradle'), build);
  writeFileSync(
    path.join(library, 'src/main/java/demo/Shared.java'),
    'package demo;\n\npublic class Shared {}\n',
  );
  writeFileSync(
    path.join(library, 'src/test/java/demo/SharedTest.java'),
    'package demo;\n\nclass SharedTest {}\n',
  );
  appendFileSync(path.join(root, 'settings.gradle'), "\ninclude 'lib'\n");
  appendFileSync(path.join(root, 'build.gradle'), rootBuild);
  writeFileSync(
    path.join(root, 'src/main/java/demo/User.java'),
    `package demo;\n\npublic class User {\n    ${user} used;\n}\n`,
  );
  return root;
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled)('a quick run of a project whose tasks need its tests', () => {
  it('starts no tests that only a jar waits for', () => {
    const root = withLibrary(TESTED_JAR, USES_LIBRARY, 'Shared');

    const findings = collectJavaFindings(root, { gradle, policy: { quick: true } });

    expect(findings.some(({ tool }) => tool === 'coupling')).toBe(true);
    expect(() => collectJavaFindings(root, { gradle, policy: {} })).toThrow(
      'the project tests ran',
    );
  }, 600_000);

  it.each([
    {
      reads: 'copies what they write',
      build: TESTS_WRITE_SOURCES,
      rootBuild: READS_SOURCES,
      user: 'Written',
    },
    {
      reads: 'zips what they write',
      build: ZIPS_SOURCES,
      rootBuild: READS_SOURCES,
      user: 'Written',
    },
    { reads: 'follows them', build: FINALIZED, rootBuild: USES_LIBRARY, user: 'Shared' },
    {
      reads: 'reads their coverage',
      build: READS_COVERAGE,
      rootBuild: USES_LIBRARY,
      user: 'Shared',
    },
  ])(
    'runs the tests when a task $reads',
    ({ build, rootBuild, user }) => {
      const root = withLibrary(build, rootBuild, user);

      const findings = collectJavaFindings(root, { gradle, policy: { quick: true } });

      expect(findings.some(({ tool }) => tool === 'coupling')).toBe(true);
    },
    300_000,
  );
});
