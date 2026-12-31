import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../java-diff.mts';
import { projectCopies } from '../test-support/views/gradle-9.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const CHECKSTYLE = `<module name="Checker"><module name="TreeWalker">
  <module name="FinalParameters"/>
  <module name="MethodName"><property name="format" value="^never$"/></module>
</module></module>
`;
const RESOURCES_ONLY = `plugins { id 'java' }
afterEvaluate { tasks.named('checkstyleMain') { source 'src/main/resources' } }
`;
const SOURCE = `package demo;

public final class Named {
  public int twice(int value) {
    return value * 2;
  }
}
`;

function projectWithCheckstyle(): string {
  const root = projects.copy('nitpicker-project-checkstyle-');
  mkdirSync(path.join(root, 'config/checkstyle'), { recursive: true });
  writeFileSync(path.join(root, 'config/checkstyle/checkstyle.xml'), CHECKSTYLE);
  writeFileSync(path.join(root, 'src/main/java/demo/Named.java'), SOURCE);
  return root;
}

function checkstyleRules(root: string, precedence?: readonly string[]): string[] {
  const toolPrecedence = precedence === undefined ? {} : { checkstyle: precedence };
  const policy = { quick: true as const, policyRoot: root, toolPrecedence };
  return collectJavaFindings(root, { gradle, policy })
    .filter(({ tool, path: file }) => tool === 'checkstyle' && file.endsWith('Named.java'))
    .map(({ rule }) => rule)
    .filter((rule) => ['FinalParameters', 'MethodName'].includes(rule));
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled)('a Gradle project with its own Checkstyle config', () => {
  it('follows the precedence of each run in the same folder', () => {
    const root = projectWithCheckstyle();

    expect(checkstyleRules(root, ['project']).toSorted()).toEqual([
      'FinalParameters',
      'MethodName',
    ]);
    expect(checkstyleRules(root, ['nitpicker', 'project'])).toEqual(['FinalParameters']);
    expect(checkstyleRules(root)).toEqual([]);
  }, 300_000);

  it('is checked when a module has input for Checkstyle but no Java files', () => {
    const root = projectWithCheckstyle();
    mkdirSync(path.join(root, 'texts/src/main/resources'), { recursive: true });
    writeFileSync(path.join(root, 'texts/src/main/resources/text.properties'), 'a=b\n');
    writeFileSync(path.join(root, 'texts/build.gradle'), RESOURCES_ONLY);
    appendFileSync(path.join(root, 'settings.gradle'), "\ninclude 'texts'\n");

    expect(checkstyleRules(root, ['project'])).toContain('FinalParameters');
  }, 300_000);
});
