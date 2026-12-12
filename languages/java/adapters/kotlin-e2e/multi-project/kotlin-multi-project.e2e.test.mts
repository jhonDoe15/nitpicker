import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { pathsOf, pathsOutsideProject } from '../../java-e2e/test-support/project-paths.mts';
import { gradle, kotlinE2eEnabled, kotlinPolicy } from '../__tests__/kotlin-e2e-project.mts';
import { collectJavaFindings } from '../test-support/views/kotlin-e2e-views.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const fixture = path.resolve(import.meta.dirname, '../../fixtures/kotlin-multi-project');

describe.skipIf(!kotlinE2eEnabled)('a Kotlin Gradle build of two projects', () => {
  let root: string;
  let findings: Finding[];

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-multi-project-'));
    cpSync(fixture, root, { recursive: true });
    findings = collectJavaFindings(root, { gradle, policy: kotlinPolicy });
  });

  afterAll(() => {
    if (typeof root === 'string') {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('names every finding by a file or folder relative to the build root', () => {
    expect(pathsOutsideProject(root, findings)).toEqual([]);
  });

  it('puts the folder of each project in the paths of the Kotlin and the Java tools', () => {
    const expected = {
      detekt: 'lib/src/main/kotlin/demo/lib/Counter.kt',
      ktlint: 'app/src/main/kotlin/demo/app/Main.kt',
      pmd: 'lib/src/main/java/demo/lib/Bridge.java',
    };

    expect(
      Object.fromEntries(
        Object.entries(expected).map(([tool, file]) => [
          tool,
          pathsOf(findings, tool).filter((found) => found === file),
        ]),
      ),
    ).toEqual(Object.fromEntries(Object.entries(expected).map(([tool, file]) => [tool, [file]])));
  });
});
