import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../../catalog/java-build.mts';
import { readCompilerFindings } from '../../../kotlin/rules/kotlin-compiler.mts';
import { gradle, kotlinE2eEnabled } from '../../__tests__/kotlin-e2e-project.mts';

const FIXTURE = path.resolve(import.meta.dirname, '../../../fixtures/kotlin-project');
const WARNINGS = `package demo

@Deprecated("use b") fun a() {}

fun names(value: Any): List<String> {
    a()
    return value as List<String>
}
`;

describe.skipIf(!kotlinE2eEnabled)('compiler lint on an older Kotlin', () => {
  let workspace: string;

  beforeAll(() => {
    workspace = mkdtempSync(path.join(tmpdir(), 'nitpicker-older-kotlin-'));
  });

  afterAll(() => {
    rmSync(workspace, { recursive: true, force: true });
  });

  function projectOn(kotlin: string): string {
    const project = path.join(workspace, kotlin);
    cpSync(FIXTURE, project, { recursive: true });
    const build = path.join(project, 'build.gradle.kts');
    writeFileSync(
      build,
      readFileSync(build, 'utf8')
        .replace(/(kotlin\("jvm"\) version ")[^"]+/u, `$1${kotlin}`)
        .replace(/(kotlinx-coroutines-core:)[\d.]+/u, '$11.8.1'),
    );
    writeFileSync(path.join(project, 'src/main/kotlin/demo/Warned.kt'), WARNINGS);
    writeFileSync(
      path.join(project, 'src/test/kotlin/demo/WarnedTest.kt'),
      WARNINGS.replaceAll(/\b(a|names)\(/gu, 'test$1('),
    );
    return project;
  }

  it.each(['1.9.25', '2.2.21'])(
    'reports the warnings of main and test sources on Kotlin %s',
    (kotlin) => {
      const project = projectOn(kotlin);
      const run = spawnSync(
        gradle,
        [
          '--console=plain',
          '--quiet',
          '--no-configuration-cache',
          '-Pnitpicker.kotlin=true',
          '-I',
          INIT_SCRIPT,
          'nitpickerKotlinLint',
          'nitpickerKotlinTestLint',
        ],
        { cwd: project, encoding: 'utf8', timeout: 170_000 },
      );

      expect(run.status, run.stdout + run.stderr).toBe(0);
      const findings = readCompilerFindings(
        path.join(project, 'build/nitpicker'),
        ['src/main/kotlin'],
        ['src/test/kotlin'],
      );
      expect(findings.map(({ rule, path: file }) => `${rule} ${path.basename(file)}`)).toEqual([
        'deprecation Warned.kt',
        'unchecked Warned.kt',
        'deprecation WarnedTest.kt',
        'unchecked WarnedTest.kt',
      ]);
    },
    180_000,
  );
});
