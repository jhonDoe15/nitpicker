import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { javaFindingsOf } from '../reporting/__tests__/kotlin-report-project.mts';
import { reportBaseOf, writeModules } from '../test-support/report-base.mts';
import { securityMessage, securitySubject, withoutDuplicateSites } from './security-advice.mts';

const PATTERN = 'SQL_INJECTION_SPRING_JDBC';
const { temporaryRoot } = useGitFixtures();

function sarif(results: unknown[]): string {
  return JSON.stringify({ runs: [{ tool: { driver: { name: 'tool', rules: [] } }, results }] });
}

function spotbugsResult(method: string, line = 10): unknown {
  return {
    ruleId: PATTERN,
    message: { text: 'Potential JDBC Injection', arguments: ['JdbcTemplate.queryForList'] },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: 'demo/Bad.java' },
          region: { startLine: line },
        },
        logicalLocations: [{ fullyQualifiedName: method }],
      },
    ],
  };
}

function projectWithSecurityReports(): string {
  const root = realpathSync(temporaryRoot('nitpicker-security-reports-'));
  const reports = writeModules(root);
  const sourceFile = path.join(root, 'src/main/java/demo/Bad.java');
  mkdirSync(path.dirname(sourceFile), { recursive: true });
  writeFileSync(sourceFile, `${Array.from({ length: 12 }, () => '').join('\n')}\n`);
  writeFileSync(
    path.join(reports, 'manifest.json'),
    JSON.stringify({ versions: {}, sourceRoots: ['src/main/java'] }),
  );
  const query = {
    ruleId: 'SpringQueryConcatenation',
    message: { text: 'Bind the value' },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: `file://${sourceFile}` },
          region: { startLine: 8 },
        },
      },
    ],
  };
  writeFileSync(path.join(reports, 'pmd.sarif'), sarif([query]));
  writeFileSync(path.join(reports, 'checkstyle.xml'), '<checkstyle version="10"></checkstyle>');
  writeFileSync(path.join(reports, 'format.txt'), '');
  writeFileSync(path.join(reports, 'structure.json'), '[]');
  writeFileSync(path.join(reports, 'classes.json'), JSON.stringify({ files: {}, classes: [] }));
  writeFileSync(path.join(reportBaseOf(root), 'duplicates.json'), JSON.stringify({ runs: [] }));
  writeFileSync(
    path.join(reports, 'spotbugs.sarif'),
    sarif([
      spotbugsResult('a.B.one()'),
      spotbugsResult('a.B.two()'),
      spotbugsResult('a.B.three()', 8),
    ]),
  );
  return root;
}

describe('readJavaFindings: find-sec-bugs', () => {
  it('gives find-sec-bugs results their advice, except a query PMD reports', () => {
    const found = javaFindingsOf(projectWithSecurityReports()).filter(
      ({ tool }) => tool === 'spotbugs',
    );

    const route = `{"rule":"spotbugs/${PATTERN}","paths":["src/main/java/demo/Bad.java"],"reason":"..."}`;

    expect(found.map(({ message }) => message)).toEqual(
      Array(2).fill(
        `${String(securityMessage(PATTERN))} If this is intended, add ${route} to "exceptions" in nitpicker.config.json.`,
      ),
    );
    expect(found.map(({ identity }) => identity)).toEqual([
      'fp:nitpicker/subject=JdbcTemplate.queryForList a.B.one',
      'fp:nitpicker/subject=JdbcTemplate.queryForList a.B.two',
    ]);
  });
});

describe('duplicate sites of empty logs', () => {
  it('keeps a row that names no rule or location, next to a PMD run without results', () => {
    const log = withoutDuplicateSites({ runs: [{ results: [{}] }] }, { runs: [{}] });

    expect(log.runs?.[0]?.results).toEqual([{}]);
    expect(securitySubject({}, 'message')).toBe('message');
  });
});
