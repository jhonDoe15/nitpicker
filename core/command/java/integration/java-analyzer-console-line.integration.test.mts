import { describe, expect, it } from 'vitest';
import { analyzeJavaSnapshot } from '../../../../languages/java/adapters/java-runner.mts';
import { fakeGradleRun as fakeGradleTools } from '../../../../languages/java/adapters/test-support/in-process-gradle.mts';
import { callUntyped } from '../../../../languages/java/adapters/typed/java-values.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { labelsOf } from '../../test-support/report-readers.mts';

const fakeGradleRun: { readonly gradle: string; readonly spawn: unknown } = fakeGradleTools;
const { temporaryRoot } = useGitFixtures();

describe('Java analyzer findings from test console output', () => {
  it('keeps a test console line that the length limit cuts at a space', () => {
    const root = temporaryRoot('nitpicker-java-console-');
    const line = `2024-05-01T12:00:01.123Z  WARN 4242 --- [main] demo.A : late ${'bean '.repeat(80)}`;
    writeFiles(root, {
      'build.gradle': "plugins { id 'java' }\n",
      'src/main/java/demo/A.java': 'package demo;\n\npublic final class A {}\n',
      'test-results/test/TEST-demo.ATest.xml': `<testsuite name="demo.ATest"><testcase classname="demo.ATest" name="works"><system-err>${line}</system-err></testcase></testsuite>`,
    });

    const findings = listOf(
      fieldOf(callUntyped(analyzeJavaSnapshot, root, { ...fakeGradleRun }), 'findings'),
    );

    expect(labelsOf(findings, 'tool', 'rule').map((label) => label.replace(' ', '/'))).toEqual([
      'test-runtime/test-console-output',
    ]);
    expect(listOf(fieldOf(findings[0], 'tokens')).at(-1)).toBe('bean');
  });
});
