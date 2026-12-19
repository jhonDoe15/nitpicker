import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import { readingFrom, rootReports } from '../../test-support/report-base.mts';
import { findingsOf } from '../../typed/java-values.mts';
import {
  projectWithReports,
  removeTemporaryReportProjects,
} from '../__tests__/java-report-project.mts';
import { readJavaFindings } from '../java-reports.mts';

const read = readingFrom(readJavaFindings);
const rule = 'GenericPackageName';
const folder = 'src/main/java/demo';
const first = `${folder}/A.java`;
const second = `${folder}/B.java`;
const third = `${folder}/C.java`;

afterEach(removeTemporaryReportProjects);

function reported(options: Readonly<Record<string, unknown>> = {}) {
  const root = projectWithReports();
  writeFileSync(path.join(root, first), '/*\npackage wrong.util;\n*/\npackage shop.util;');
  writeFileSync(path.join(root, second), 'package shop.util;');
  writeFileSync(path.join(root, third), 'package other.util;');
  const results = [second, third, first].map((file) => ({
    ruleId: rule,
    message: { text: 'Give this package a specific name.' },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: `file://${root}/${file}` },
          region: { startLine: file === first ? 4 : 1 },
        },
      },
    ],
  }));
  const report = { runs: [{ tool: { driver: { name: 'PMD', rules: [] } }, results }] };
  writeFileSync(path.join(rootReports(root), 'pmd.sarif'), JSON.stringify(report));
  return findingsOf(read(root, options).findings).filter((finding) => finding.rule === rule);
}

it('lists all files once per declared package at its alphabetically first file', () => {
  const findings = reported();

  expect(findings.map(({ path: file }) => file).sort()).toEqual([first, third]);
  expect(findings.find(({ path: file }) => file === first)).toMatchObject({
    location: { line: 4 },
    message: expect.stringContaining(`Package shop.util is declared in ${first}, ${second}.`),
  });
});

it('leaves a file exception separate so it cannot hide its package peers', () => {
  const findings = reported({
    modulePath: 'server',
    exceptions: [{ rule: `pmd/${rule}`, paths: [`server/${first}`], reason: 'Framework package' }],
  });

  expect(findings.map(({ path: file }) => file).sort()).toEqual([first, second, third]);
});
