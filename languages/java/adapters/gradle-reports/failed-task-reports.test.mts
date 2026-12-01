import { mkdirSync, mkdtempSync, readFileSync, existsSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { markTasksNotRun, toolTaskKeepsProject } from './failed-task-reports.mts';
import { readFinishedModules } from './report-modules.mts';

const roots: string[] = [];
function base(files: Record<string, string>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'failed-task-reports-'));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return root;
}
afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('a failed tool task', () => {
  it('keeps its project except for nitpickerJava and tasks without a not-run reading', () => {
    expect(['nitpickerPmd', 'nitpickerJacoco', 'nitpickerCpd'].map(toolTaskKeepsProject)).toEqual([
      true,
      true,
      true,
    ]);
    expect(['nitpickerJava', 'nitpickerForbiddenApis'].map(toolTaskKeepsProject)).toEqual([
      false,
      false,
    ]);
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
    ]);

    const read = (name: string): string => readFileSync(path.join(root, name), 'utf8');
    expect([
      read('pmd.sarif'),
      read('jacoco.xml'),
      existsSync(path.join(root, 'cpd.xml')),
      read('errorprone-skipped.txt'),
      read('spotbugs.sarif').includes('"results"'),
    ]).toEqual([
      '{"version":"2.1.0","runs":[]}',
      '<report name="no main classes"></report>',
      false,
      'its Gradle task nitpickerErrorProne failed',
      true,
    ]);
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

    const report = readFinishedModules(
      root,
      'java',
      new Set(),
      new Map([[':a', ['nitpickerPmd']]]),
    );

    expect([
      report.modules.map((module) => module.path),
      readFileSync(path.join(root, 'module-a/pmd.sarif'), 'utf8'),
      readFileSync(path.join(root, 'module-b/pmd.sarif'), 'utf8'),
    ]).toEqual([[':a', ':b'], '{"version":"2.1.0","runs":[]}', '{"kept":true}']);
  });
});
