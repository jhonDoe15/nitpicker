import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../../java-diff.mts';
import { projectCopies } from '../../test-support/views/gradle-9.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const TESTED_BUILD_LOGIC = `plugins { id 'java-gradle-plugin' }
def snippets = layout.buildDirectory.dir('snippets')
tasks.named('test') {
  outputs.dir(snippets)
  doFirst { throw new GradleException('the build logic tests ran') }
}
def docs = tasks.register('docs') {
  dependsOn 'test'
  inputs.dir(snippets)
  outputs.file(layout.buildDirectory.file('docs.txt'))
  doLast { outputs.files.singleFile.text = 'docs' }
}
tasks.named('jar') { from docs }
`;
const PLUGIN = `
gradlePlugin { plugins { probe { id = 'probe'; implementationClass = 'Probe' } } }
`;
const PLUGIN_CLASS = `import org.gradle.api.*;
public class Probe implements Plugin<Project> { public void apply(Project project) {} }
`;

function addBuildLogic(folder: string, extra: string): void {
  const sources = path.join(folder, 'src/main/java');
  const tests = path.join(folder, 'src/test/java');
  mkdirSync(sources, { recursive: true });
  mkdirSync(tests, { recursive: true });
  writeFileSync(path.join(folder, 'build.gradle'), `${TESTED_BUILD_LOGIC}${extra}`);
  writeFileSync(path.join(sources, 'Probe.java'), PLUGIN_CLASS);
  writeFileSync(path.join(tests, 'ProbeTest.java'), 'public class ProbeTest {}\n');
}

function withBuildSource(): string {
  const root = projects.copy('nitpicker-build-logic-tests-');
  addBuildLogic(path.join(root, 'buildSrc'), '');
  return root;
}

function withIncludedBuild(): string {
  const root = projects.copy('nitpicker-build-logic-tests-');
  addBuildLogic(path.join(root, 'logic'), PLUGIN);
  writeFileSync(path.join(root, 'logic/settings.gradle'), "rootProject.name = 'logic'\n");
  const settings = path.join(root, 'settings.gradle');
  writeFileSync(
    settings,
    `pluginManagement { includeBuild 'logic' }\nplugins { id 'probe' apply false }\n${readFileSync(settings, 'utf8')}`,
  );
  return root;
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled).each([
  { where: 'buildSrc', project: withBuildSource },
  { where: 'an included build', project: withIncludedBuild },
])('a project whose build logic in $where needs its tests', ({ project }) => {
  it('is checked by a quick run without running those tests', () => {
    const findings = collectJavaFindings(project(), { gradle, policy: { quick: true } });

    expect(findings.some(({ tool }) => tool === 'coupling')).toBe(true);
  }, 300_000);

  it('runs those tests in a full run', () => {
    expect(() => collectJavaFindings(project(), { gradle, policy: {} })).toThrow(
      'the build logic tests ran',
    );
  }, 300_000);
});
