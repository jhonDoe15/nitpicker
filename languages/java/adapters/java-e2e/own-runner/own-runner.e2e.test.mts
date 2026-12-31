import { cpSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { askGradle } from '../../../builds/gradle-answer/ask-gradle.mts';
import { writeTree } from '../../../builds/gradle-answer/test-support/write-tree.mts';
import { UNUSUAL_BUILD } from './test-support/unusual-build.mts';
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

function checked(root: string, environment: Record<string, string>): JavaReport {
  return buildFindings(root, {
    gradle,
    environment: { ...process.env, ...environment },
    policy: { preset: 'java', quick: true },
  });
}

describe.skipIf(!enabled).each([
  [
    'two projects and an extra test source set',
    68,
    (root: string) => {
      cpSync(fixture, root, { recursive: true });
    },
  ],
  [
    'modules without code, copies and an excluded file',
    85,
    (root: string) => {
      writeTree(root, UNUSUAL_BUILD);
    },
  ],
] as const)('a Gradle build checked by the own runner: %s', (_kind, count, write) => {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-own-runner-'));
  let own: JavaReport;
  let tasks: JavaReport;

  beforeAll(() => {
    write(root);
    tasks = checked(root, {});
    own = checked(root, { NITPICKER_JAVA_RUNNER: 'own' });
  }, 300_000);

  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });

  it('reports what the Gradle tasks report', () => {
    expect(comparable(own)).toEqual(comparable(tasks));
    expect(own.findings).toHaveLength(count);
    expect(own.runNotes).toEqual(tasks.runNotes);
  });

  it('leaves no report folder', () => {
    const folders = readdirSync(root, { recursive: true, encoding: 'utf8' });

    expect(folders.filter((name) => path.basename(name) === 'target')).toEqual([]);
  });
});

describe.skipIf(!enabled)('the projects a module requires', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-required-projects-'));
  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });

  it('include those of its tests, and those a platform without code names', () => {
    writeTree(root, UNUSUAL_BUILD);
    const { modules } = askGradle(root, {
      gradle,
      environment: process.env,
      tools: { pmd: ['net.sourceforge.pmd:pmd-java:7.0.0'] },
    });

    expect(modules.map((module) => [module.path, module.requires])).toEqual([
      [':app', [':empty', ':platform', ':testkit']],
      [':empty', []],
      [':testkit', []],
    ]);
  }, 120_000);
});
