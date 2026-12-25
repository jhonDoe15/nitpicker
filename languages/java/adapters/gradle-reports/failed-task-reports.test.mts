import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { markTasksNotRun, toolTaskKeepsProject } from './failed-task-reports.mts';
import { readFinishedModules } from './report-modules.mts';

const base = scratchTrees('failed-task-reports-');

describe('a failed tool task', () => {
  it('keeps its project except for nitpickerJava and tasks without a not-run reading', () => {
    expect(
      ['nitpickerPmd', 'nitpickerJacoco', 'nitpickerCpd', 'nitpickerErrorProneEngine'].map(
        toolTaskKeepsProject,
      ),
    ).toEqual([true, true, true, true]);
    expect(['nitpickerJava', 'nitpickerForbiddenApis'].map(toolTaskKeepsProject)).toEqual([
      false,
      false,
    ]);
  });

  it("keeps its project when a Checkstyle task's engine step fails, with that task's report blank", () => {
    const root = base({
      'checkstyle.xml': '<checkstyle><file',
      'checkstyle-integrationTest.xml': '<x',
    });

    markTasksNotRun(root, [
      'nitpickerCheckstyleMainEngine',
      'nitpickerCheckstyleIntegrationTestEngine',
    ]);

    expect(
      ['nitpickerCheckstyleMainEngine', 'nitpickerCheckstyleTestEngine'].map(toolTaskKeepsProject),
    ).toEqual([true, true]);
    expect(
      ['checkstyle.xml', 'checkstyle-integrationTest.xml'].map((name) =>
        readFileSync(path.join(root, name), 'utf8'),
      ),
    ).toEqual(['<checkstyle></checkstyle>', '<checkstyle></checkstyle>']);
  });

  it('keeps the report detekt wrote without its crashed rule, and blanks a missing one', () => {
    const written = base({ 'detekt.sarif': '{"version":"2.1.0","runs":[{}]}' });
    const missing = base({});

    markTasksNotRun(written, ['nitpickerDetekt']);
    markTasksNotRun(missing, ['nitpickerDetekt']);

    expect(toolTaskKeepsProject('nitpickerDetekt')).toBe(true);
    expect(
      [written, missing].map((root) => readFileSync(path.join(root, 'detekt.sarif'), 'utf8')),
    ).toEqual(['{"version":"2.1.0","runs":[{}]}', '{"version":"2.1.0","runs":[]}']);
  });

  it('replaces its partial reports with what a tool that did not run leaves', () => {
    const root = base({
      'pmd.sarif': '{"half written',
      'jacoco.xml': '<report><partial',
      'cpd.xml': '<pmd-cpd',
      'spotbugs.sarif': '{"version":"2.1.0","runs":[{"results":[1]}]}',
    });

    markTasksNotRun(root, [
      'nitpickerPmd',
      'nitpickerJacoco',
      'nitpickerCpd',
      'nitpickerErrorProne',
      'nitpickerForbiddenApis',
    ]);

    const read = (name: string): string => readFileSync(path.join(root, name), 'utf8');
    expect([
      read('pmd.sarif'),
      read('jacoco.xml'),
      existsSync(path.join(root, 'cpd.xml')),
      read('errorprone-skipped.txt'),
      read('spotbugs.sarif'),
    ]).toEqual([
      '{"version":"2.1.0","runs":[]}',
      '<report name="no main classes"></report>',
      false,
      'its Gradle task nitpickerErrorProne failed',
      '{"version":"2.1.0","runs":[{"results":[1]}]}',
    ]);
  });

  it('notes Error Prone as not run when its engine step failed', () => {
    const root = base({});

    markTasksNotRun(root, ['nitpickerErrorProneEngine']);

    expect(readFileSync(path.join(root, 'errorprone-skipped.txt'), 'utf8')).toBe(
      'its Gradle task nitpickerErrorProneEngine failed',
    );
  });

  it('is cleaned in the kept project only, while the other project is read as it is', () => {
    const root = base({
      'modules.json': JSON.stringify([
        { key: 'module-a', path: ':a', dir: 'a' },
        { key: 'module-b', path: ':b', dir: 'b' },
      ]),
      'module-a/manifest.json': '{}',
      'module-a/pmd.sarif': '{"half written',
      'module-b/manifest.json': '{}',
      'module-b/pmd.sarif': '{"kept":true}',
    });

    const report = readFinishedModules(root, 'java', {
      projects: new Set(),
      tasks: new Map([[':a', ['nitpickerPmd']]]),
    });

    expect([
      report.modules.map((module) => module.path),
      readFileSync(path.join(root, 'module-a/pmd.sarif'), 'utf8'),
      readFileSync(path.join(root, 'module-b/pmd.sarif'), 'utf8'),
    ]).toEqual([[':a', ':b'], '{"version":"2.1.0","runs":[]}', '{"kept":true}']);
  });
});
