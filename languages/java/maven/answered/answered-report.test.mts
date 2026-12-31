import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { answeredReportReader } from './answered-report.mts';

const projectWith = useTempProjects('nitpicker-answered-report-');
const REPORTS = 'target/nitpicker';
const SHARED = 'common/java/demo/Shared.java';
const EMPTY_RUN = JSON.stringify({ runs: [] });

function moduleReports(directory: string): Record<string, string> {
  const reports = {
    'manifest.json': JSON.stringify({
      sourceRoots: ['src/main/java', '../common/java'],
      testSourceRoots: [],
    }),
    'pmd.sarif': EMPTY_RUN,
    'spotbugs.sarif': EMPTY_RUN,
    'errorprone.json': '[]',
    'format.txt': '',
    'checkstyle.xml': '<checkstyle version="10.21.1"></checkstyle>',
    'structure.json': '[]',
    'classes.json': JSON.stringify({
      files: { [SHARED]: { package: 'demo', imports: [] } },
      classes: [{ file: SHARED, name: 'Shared', kind: 'class', start: 1, methods: 21, fields: 0 }],
    }),
    'jdeps.txt': '',
    'jdeps-classes.txt': 'demo.Shared\n',
    'dependencies.json': JSON.stringify({
      buildFile: `${directory}/build.gradle`,
      analyzed: true,
      declared: [],
    }),
  };
  return Object.fromEntries(
    Object.entries(reports).map(([name, text]) => [`${directory}/${REPORTS}/${name}`, text]),
  );
}

describe('answeredReportReader', () => {
  it.each([':renamed', ':'])(
    'places the findings of a shared folder from the checked folder: %s',
    (name) => {
      const root = projectWith({
        ...moduleReports('user'),
        [SHARED]: 'package demo;\n',
        [`${REPORTS}/duplicates.json`]: EMPTY_RUN,
      });
      const user = path.join(root, 'user');
      const modules = [
        { path: name, directory: user },
        { path: ':unaffected', directory: path.join(root, 'other') },
      ];

      const { findings } = answeredReportReader(modules)(root, [user], {
        reportDirectory: REPORTS,
        quick: true,
      });

      expect(
        findings
          .filter(({ tool }) => tool === 'structure')
          .map((found) => [found.rule, found.path]),
      ).toEqual([['class-methods-limit', SHARED]]);
    },
  );
});
