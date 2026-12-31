import { cpSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { buildFindings } from '../../collect/build-findings.mts';
import type { JavaReport } from '../../typed/java-run-options.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.join(import.meta.dirname, '../../fixtures/multi-project');
const FOLDER_OF_ITS_OWN = /\/build\/nitpicker[^/\s]*|nitpicker-[\w-]+/gu;

function comparable({ findings }: JavaReport): string[] {
  return findings
    .map(({ tool, rule, path: file, identity, message }) =>
      JSON.stringify([tool, rule, file, identity, message]).replaceAll(FOLDER_OF_ITS_OWN, ''),
    )
    .toSorted();
}

describe.skipIf(!enabled)('a Gradle build checked by the own runner', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-own-runner-'));
  let own: JavaReport;
  let tasks: JavaReport;

  function checked(environment: Record<string, string>): JavaReport {
    return buildFindings(root, {
      gradle,
      environment: { ...process.env, ...environment },
      policy: { preset: 'java', quick: true },
    });
  }

  beforeAll(() => {
    cpSync(fixture, root, { recursive: true });
    tasks = checked({});
    own = checked({ NITPICKER_JAVA_RUNNER: 'own' });
  }, 300_000);

  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });

  it('reports what the Gradle tasks report, for two projects and an extra source set', () => {
    expect(own.findings.length).toBeGreaterThan(0);
    expect(comparable(own)).toEqual(comparable(tasks));
    expect(own.runNotes).toEqual(tasks.runNotes);
  });

  it('leaves no report folder in the projects', () => {
    expect(
      ['app', 'lib'].flatMap((project) =>
        readdirSync(path.join(root, project)).filter((name) => name === 'target'),
      ),
    ).toEqual([]);
  });
});
