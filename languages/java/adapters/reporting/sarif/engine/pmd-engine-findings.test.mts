import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import type { SarifLog } from '../../../jpa/jpa-types.mts';
import { readSarifReport } from '../sarif-reports.mts';
import { readPmdReport, withEngineResults } from './pmd-engine-findings.mts';

const projectWith = useTempProjects('nitpicker-pmd-report-');

function result(
  rule: string,
  file: string,
  place: readonly [number, number],
): Record<string, unknown> {
  return {
    ruleId: rule,
    message: { text: `${rule} found` },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: `file://${file}` },
          region: { startLine: place[0], startColumn: place[1] },
        },
      },
    ],
  };
}

function note(file: string, text: string): Record<string, unknown> {
  return {
    locations: [{ physicalLocation: { artifactLocation: { uri: `file://${file}` } } }],
    message: { text },
  };
}

function rulesOf(log: SarifLog): unknown[] {
  return (log.runs ?? []).flatMap((run) => (run.results ?? []).map(({ ruleId }) => ruleId));
}

describe('withEngineResults', () => {
  it('puts the findings of the engine among the findings of PMD in report order', () => {
    const pmd = {
      version: '2.1.0',
      runs: [
        {
          tool: { driver: { name: 'PMD' } },
          results: [result('B', '/p/A.java', [2, 1]), result('D', '/p/B.java', [1, 1])],
        },
      ],
    };
    const engine = {
      runs: [
        {
          results: [
            result('E', '/p/B.java', [1, 1]),
            result('C', '/p/A.java', [2, 9]),
            result('A', '/p/A.java', [1, 4]),
          ],
        },
      ],
    };

    const merged = withEngineResults(pmd, engine);

    expect(rulesOf(merged)).toEqual(['A', 'B', 'C', 'D', 'E']);
    expect(merged.runs?.[0]?.['tool']).toEqual({ driver: { name: 'PMD' } });
  });

  it('drops what the engine found in a file PMD could not read', () => {
    const pmd = {
      runs: [
        {
          results: [],
          invocations: [
            {
              toolExecutionNotifications: [
                note('/p/Broken.java', 'ParseException: Parse exception in file'),
                note('/p/Fine.java', 'Rule applied on node ASTMethodCall'),
              ],
            },
          ],
        },
      ],
    };
    const engine = {
      runs: [
        { results: [result('A', '/p/Broken.java', [1, 1]), result('B', '/p/Fine.java', [1, 1])] },
      ],
    };

    expect(rulesOf(withEngineResults(pmd, engine))).toEqual(['B']);
  });

  it('keeps the findings of the engine when PMD wrote no run', () => {
    const engine = {
      runs: [{ tool: { driver: { name: 'PMD' } }, results: [result('A', '/p/A.java', [1, 1])] }],
    };

    expect(rulesOf(withEngineResults({ version: '2.1.0', runs: [] }, engine))).toEqual(['A']);
  });
});

describe('withEngineResults of reports with parts left out', () => {
  const bare = { ruleId: 'Bare' };
  const noUri = {
    ruleId: 'NoUri',
    locations: [{ physicalLocation: { region: { startLine: 1 } } }],
  };

  it('orders a finding without a place or a message first, and reads a run without results', () => {
    const pmd = {
      runs: [
        {
          invocations: [
            { toolExecutionNotifications: [{ ...note('/p/Other.java', ''), message: {} }] },
          ],
        },
        {},
      ],
    };
    const engine = { runs: [{ results: [noUri, bare] }, {}] };

    expect(rulesOf(withEngineResults(pmd, engine))).toEqual(['Bare', 'NoUri']);
  });

  it('merges two reports that hold no run', () => {
    expect(withEngineResults({ version: '2.1.0' }, {})).toEqual({
      version: '2.1.0',
      runs: [{ results: [] }],
    });
  });
});

describe('readPmdReport', () => {
  it('reads the report of PMD alone when the engine did not run', () => {
    const root = projectWith({
      'pmd.sarif': JSON.stringify({ runs: [{ results: [result('A', '/p/A.java', [1, 1])] }] }),
    });

    expect(rulesOf(readPmdReport(root, readSarifReport))).toEqual(['A']);

    writeFileSync(
      path.join(root, 'pmd-engine.sarif'),
      JSON.stringify({ runs: [{ results: [result('B', '/p/A.java', [1, 2])] }] }),
    );

    expect(rulesOf(readPmdReport(root, readSarifReport))).toEqual(['A', 'B']);
  });
});
