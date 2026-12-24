import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import type { SarifLog } from '../../../jpa/jpa-types.mts';
import { readSarifReport } from '../sarif-reports.mts';
import { readSpotbugsReport, withSpotbugsEngineResults } from './spotbugs-engine-findings.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-merge-');

function result(rule: string, args: readonly string[], line = 1): Record<string, unknown> {
  return {
    ruleId: rule,
    message: { text: rule, arguments: args },
    locations: [
      { physicalLocation: { artifactLocation: { uri: 'p/A.java' }, region: { startLine: line } } },
    ],
  };
}

function log(...results: readonly Record<string, unknown>[]): SarifLog {
  return { version: '2.1.0', runs: [{ tool: { driver: { name: 'SpotBugs' } }, results }] };
}

function shown(merged: SarifLog): unknown[] {
  return (merged.runs ?? []).flatMap((run) =>
    (run.results ?? []).map((entry) => [entry.ruleId, ...(entry.message?.arguments ?? [])]),
  );
}

describe('withSpotbugsEngineResults', () => {
  it('adds the findings of the engine after those of SpotBugs, class by class', () => {
    const spotbugs = log(result('URF_UNREAD_FIELD', ['p.A.f']));
    const engine = log(
      result('EI_EXPOSE_REP2', ['p.B.set(Date)', 'B.d'], 9),
      result('EI_EXPOSE_REP2', ['p.A.set(Date)', 'A.d'], 8),
      result('EI_EXPOSE_REP2', ['p.A.set(Date)', 'A.d'], 6),
      result('CT_CONSTRUCTOR_THROW', ['p.A', 'new p.A()'], 4),
      result('EI_EXPOSE_REP', ['p.A.get()', 'A.d'], 5),
    );

    const merged = withSpotbugsEngineResults(spotbugs, engine);

    expect(shown(merged)).toStrictEqual([
      ['URF_UNREAD_FIELD', 'p.A.f'],
      ['CT_CONSTRUCTOR_THROW', 'p.A', 'new p.A()'],
      ['EI_EXPOSE_REP', 'p.A.get()', 'A.d'],
      ['EI_EXPOSE_REP2', 'p.A.set(Date)', 'A.d'],
      ['EI_EXPOSE_REP2', 'p.A.set(Date)', 'A.d'],
      ['EI_EXPOSE_REP2', 'p.B.set(Date)', 'B.d'],
    ]);
    const lines = (merged.runs?.[0]?.results ?? []).map(
      (entry) => entry.locations?.[0]?.physicalLocation?.region,
    );
    expect(lines.slice(3, 5)).toStrictEqual([{ startLine: 6 }, { startLine: 8 }]);
  });

  it('adds nothing when SpotBugs left no run', () => {
    const empty: SarifLog = { version: '2.1.0', runs: [] };

    expect(
      withSpotbugsEngineResults(empty, log(result('EI_EXPOSE_REP', ['p.A.get()', 'A.d']))),
    ).toBe(empty);
  });

  it('adds nothing when the engine wrote no run or a run without results', () => {
    const spotbugs = log(result('URF_UNREAD_FIELD', ['p.A.f']));
    const withoutResults: SarifLog = {
      version: '2.1.0',
      runs: [{ tool: { driver: { name: 'SpotBugs' } } }],
    };
    const withoutRuns: SarifLog = { version: '2.1.0' };

    expect(shown(withSpotbugsEngineResults(spotbugs, withoutRuns))).toStrictEqual([
      ['URF_UNREAD_FIELD', 'p.A.f'],
    ]);
    expect(shown(withSpotbugsEngineResults(spotbugs, withoutResults))).toStrictEqual([
      ['URF_UNREAD_FIELD', 'p.A.f'],
    ]);
  });

  it('adds the engine findings to a SpotBugs run that has no results', () => {
    const bare: SarifLog = { version: '2.1.0', runs: [{ tool: { driver: { name: 'SpotBugs' } } }] };

    expect(
      shown(withSpotbugsEngineResults(bare, log(result('EI_EXPOSE_REP', ['p.A.get()', 'A.d'])))),
    ).toStrictEqual([['EI_EXPOSE_REP', 'p.A.get()', 'A.d']]);
  });

  it('reads the report of SpotBugs with or without the one of the engine', () => {
    const root = projectWith({});
    writeFileSync(
      path.join(root, 'spotbugs.sarif'),
      JSON.stringify(log(result('URF_UNREAD_FIELD', ['p.A.f']))),
    );

    expect(shown(readSpotbugsReport(root, readSarifReport))).toStrictEqual([
      ['URF_UNREAD_FIELD', 'p.A.f'],
    ]);
    writeFileSync(
      path.join(root, 'spotbugs-engine.sarif'),
      JSON.stringify(log(result('EI_EXPOSE_REP', ['p.A.get()', 'A.d']))),
    );
    expect(shown(readSpotbugsReport(root, readSarifReport))).toStrictEqual([
      ['URF_UNREAD_FIELD', 'p.A.f'],
      ['EI_EXPOSE_REP', 'p.A.get()', 'A.d'],
    ]);
  });
});

describe('withSpotbugsEngineResults of reports with parts left out', () => {
  it('orders an added result without a rule or a place before the others', () => {
    const merged = withSpotbugsEngineResults(log(), {
      runs: [{ results: [result('B', ['p.A']), {}] }, {}],
    });

    expect(shown(merged)).toEqual([[undefined], ['B', 'p.A']]);
  });

  it('adds nothing when the engine report holds no run', () => {
    expect([
      shown(withSpotbugsEngineResults({ runs: [{}] }, {})),
      withSpotbugsEngineResults({}, {}),
    ]).toEqual([[], {}]);
  });
});
