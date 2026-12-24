import { describe, expect, it } from 'vitest';
import { ruffFindings } from './python-reports.mts';
import type { ExceptionEntry } from './configuration/python-exceptions.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

const root = '/work/project';
type Result = { rule: string; text: string; line: number };

const sarif = (...results: Result[]) => ({
  runs: [
    {
      tool: { driver: { name: 'ruff' } },
      results: results.map(({ rule, text, line }) => ({
        ruleId: rule,
        level: 'error',
        message: { text },
        locations: [
          {
            physicalLocation: {
              artifactLocation: { uri: `file://${root}/src/a.py` },
              region: { startLine: line, startColumn: 1 },
            },
          },
        ],
      })),
    },
  ],
});
const identities = (log: unknown) =>
  ruffFindings(log, { roots: [root], projectRoot: root }).map(({ identity }) => identity);

describe('ruff findings', () => {
  it('keep the identity of a redefinition when the code above it moves', () => {
    const before = sarif({
      rule: 'F811',
      text: 'Redefinition of unused `dup` from line 5',
      line: 9,
    });
    const after = sarif({
      rule: 'F811',
      text: 'Redefinition of unused `dup` from line 10',
      line: 14,
    });

    expect(identities(after)).toEqual(['fp:nitpicker/subject=Redefinition of unused `dup`']);
    expect(identities(after)).toEqual(identities(before));
  });

  it('read a result without a message', () => {
    const log = sarif({ rule: 'F811', text: 'x', line: 1 });
    const results = log.runs[0]?.results.map(({ ruleId, level, locations }) => ({
      ruleId,
      level,
      locations,
    }));

    expect(identities({ runs: [{ ...log.runs[0], results }] })).toEqual(['sarif:bc9d0cf904e952b1']);
  });

  it('keep the line in the message', () => {
    const [finding] = ruffFindings(
      sarif({ rule: 'F811', text: 'Redefinition of unused `dup` from line 10', line: 14 }),
      { roots: [root], projectRoot: root },
    );

    expect(finding?.message).toBe('Redefinition of unused `dup` from line 10');
  });
});

describe('ruff findings that depend on the source', () => {
  const at = (uri: string, rule: string) => ({
    ruleId: rule,
    level: 'error',
    message: { text: rule },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri },
          region: { startLine: 1, startColumn: 1 },
        },
      },
    ],
  });

  function rulesOf(
    results: readonly (readonly [string, string])[],
    projectRoot: string,
    exceptions: readonly ExceptionEntry[] = [],
  ) {
    const log = {
      runs: [{ tool: { driver: { name: 'ruff' } }, results: results.map(([u, r]) => at(u, r)) }],
    };
    return ruffFindings(log, { roots: [projectRoot], projectRoot, exceptions }).map(
      ({ rule }) => rule,
    );
  }

  it('reads the line of the file to tell a labelled comment from commented code', () => {
    const projectRoot = temporaryRoot('nitpicker-ruff-source-');
    writeFiles(projectRoot, { 'a.py': '# Note: keep = 1\n', 'b.py': '# x = 1\n' });
    const results: [string, string][] = [
      [`file://${projectRoot}/a.py`, 'ERA001'],
      [`file://${projectRoot}/b.py`, 'ERA001'],
      [`file://${projectRoot}/gone.py`, 'ERA001'],
    ];

    expect(rulesOf(results, projectRoot)).toEqual(['ERA001', 'ERA001']);
  });

  it('keeps the overlapping finding of a line whose owner an exception lifts', () => {
    const both: [string, string][] = [
      [`file://${root}/src/a.py`, 'LOG015'],
      [`file://${root}/src/a.py`, 'G010'],
    ];
    const lifted = [{ rule: 'LOG015', paths: ['src/a.py'], reason: 'r' }];

    expect([rulesOf(both, root), rulesOf(both, root, lifted)]).toEqual([
      ['LOG015'],
      ['LOG015', 'G010'],
    ]);
  });
});
