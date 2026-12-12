import { mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  analyzeJavaSnapshot as untypedAnalyzeJavaSnapshot,
  readRunnerPolicy,
} from '../../languages/java/adapters/java-runner.mts';
import { resolveHeadPolicy } from '../../languages/typescript/preset/head-policy.mts';
import { withHeadPolicyFile } from '../../shared/head-policy.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { resolveComparison } from '../diff/git/repository/git.mts';
import { fakeGradleRun } from '../../languages/java/adapters/test-support/in-process-gradle.mts';
import { comparisonPolicy } from './resolve.mts';
import { fieldOf, parseJson, textsOf } from '../../shared/values/readers.mts';
import { loadAllLanguages } from '../languages/language-table.mts';

await loadAllLanguages();

const { createGitRepository } = useGitFixtures();

const analyzeJavaSnapshot: (projectRoot: string, host: object) => unknown =
  untypedAnalyzeJavaSnapshot;

const indented = (width: number) =>
  `package demo;\n\npublic final class A {\n${' '.repeat(width)}private int a;\n}\n`;
const projects: string[] = [];

afterEach(() => {
  for (const root of projects.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function gradleProperties(width: number): string[] {
  const { root } = createGitRepository({
    'nitpicker.config.json': '{ "preset": "kotlin" }\n',
    'src/main/java/demo/A.java': indented(width),
    'src/main/kotlin/demo/B.kt': 'package demo\n\nclass B\n',
  });
  const config = { preset: 'kotlin' };
  const headPolicy = comparisonPolicy(
    {
      config,
      currentProjectRoot: root,
      headPolicy: resolveHeadPolicy(config, root),
      stdout: { write: () => undefined },
      repositoryRoot: root,
      base: { baseRef: 'main' },
    },
    resolveComparison,
  );
  const policy: unknown = withHeadPolicyFile(headPolicy, (file: string) =>
    fieldOf(
      readRunnerPolicy(['--project-root', root, '--preset', 'kotlin'], {
        NITPICKER_POLICY: file,
      }),
      'policy',
    ),
  );
  const project = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-style-')));
  projects.push(project);
  analyzeJavaSnapshot(project, { ...fakeGradleRun, policy });
  return textsOf(parseJson(readFileSync(path.join(project, 'build/gradle-args.json'), 'utf8')));
}

describe('the Java style of a kotlin-preset project', () => {
  it('follows 4-space Java files with --aosp and keeps Google for 2-space ones', () => {
    const style = (width: number) =>
      gradleProperties(width).filter((argument) => argument.startsWith('-Pnitpicker.java.style'));

    expect(style(4)).toEqual(['-Pnitpicker.java.style=aosp']);
    expect(style(2)).toEqual([]);
  });
});
