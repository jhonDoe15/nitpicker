import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readJavaFindings as readFindings } from '../../reporting/java-reports.mts';
import { findingsOf } from '../../typed/java-values.mts';
import {
  projectWithReports,
  removeTemporaryReportProjects,
} from '../../reporting/__tests__/java-report-project.mts';
import { readingFrom, reportBaseOf, rootReports } from '../../test-support/report-base.mts';

const readJavaFindings = readingFrom(readFindings);

function answered(tool: string, rule: string) {
  return { tool, rule, path: `src/main/java/demo/${rule}.java`, message: rule, identity: rule };
}

function springProject(): string {
  const root = projectWithReports();
  writeFileSync(
    path.join(rootReports(root), 'manifest.json'),
    JSON.stringify({ sourceRoots: ['src/main/java'], spring: true }),
  );
  return root;
}

afterEach(() => {
  removeTemporaryReportProjects();
});

describe('the parts another process computed', () => {
  it('are reported as they were answered', () => {
    const classUses = vi.fn(() => [answered('structure', 'sentinel-class-use')]);
    const springFindings = vi.fn(() => [answered('spring', 'sentinel-spring')]);

    const { findings } = readJavaFindings(springProject(), { classUses, springFindings });
    const rules = findingsOf(findings).map(({ rule }) => rule);

    expect(rules.filter((rule) => rule.startsWith('sentinel'))).toEqual([
      'sentinel-class-use',
      'sentinel-spring',
    ]);
    expect(classUses).toHaveBeenCalledOnce();
    expect(springFindings).toHaveBeenCalledOnce();
  });

  it('are waited for before the duplicates they write are read', () => {
    const root = springProject();
    const report = path.join(reportBaseOf(root), 'duplicates.json');
    const written = readFileSync(report, 'utf8');
    const before = findingsOf(readJavaFindings(root).findings);
    rmSync(report);
    const awaitDuplicates = vi.fn(() => {
      writeFileSync(report, written);
    });

    const after = findingsOf(readJavaFindings(root, { awaitDuplicates }).findings);

    expect(after).toEqual(before);
    expect(after.map(({ rule }) => rule)).toContain('duplicate-clone');
    expect(awaitDuplicates).toHaveBeenCalledOnce();
  });
});
