import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { spotbugsPlanIn, engineWriting, type Started } from '../../test-support/engine-writing.mts';
import { flagValue } from '../../test-support/engine-flags.mts';
import { SPOTBUGS_ENGINE_SARIF, type SpotbugsEnginePlan } from '../spotbugs-engine.mts';
import { finishedSpotbugsRun } from '../test-support/finished-run.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-generated-');

const environment = { NITPICKER_ENGINE: process.execPath };
const RETURNED = 'p.A.get() may expose internal representation by returning A.date';

function planIn(): SpotbugsEnginePlan {
  return spotbugsPlanIn(projectWith({}));
}

function finding(file: string): Record<string, unknown> {
  return { file, rule: 'EI_EXPOSE_REP', line: 4, column: 1, message: RETURNED };
}

function reportedCount(plan: SpotbugsEnginePlan): number {
  const sarif = parseJson(readFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), 'utf8'));
  return listOf(fieldOf(listOf(fieldOf(sarif, 'runs'))[0], 'results')).length;
}

describe('generated sources on the SpotBugs engine', () => {
  it('reads them as context and keeps their findings out of the report', () => {
    const plan = planIn();
    const generated = path.join(plan.reportDir, 'gen');
    const file = path.join(generated, 'p/Gen.java');
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, '');
    const started: Started[] = [];
    const run = engineWriting(
      { findings: [finding(file), finding(plan.sources[0] ?? '')] },
      started,
    );

    finishedSpotbugsRun({ ...plan, generatedRoots: [generated] }, environment, { run });
    const context = reportedCount(plan);
    const analyzing = { ...plan, generatedRoots: [generated], analyzeGenerated: true };
    finishedSpotbugsRun(analyzing, environment, { run });
    const analyzed = reportedCount(plan);

    const listed = readFileSync(path.join(plan.reportDir, 'spotbugs-engine-sources.txt'), 'utf8');
    expect(listed).toBe(`${[file, ...plan.sources].toSorted().join('\n')}\n`);
    expect(flagValue(started[0]?.argumentList, '--spotbugs-context-roots')).toBe(generated);
    expect(flagValue(started[1]?.argumentList, '--spotbugs-context-roots')).toBeUndefined();
    expect([context, analyzed]).toStrictEqual([1, 2]);
  });

  it('does not start the engine when every source is generated', () => {
    const plan = planIn();
    const generated = path.join(plan.reportDir, 'gen');
    mkdirSync(generated);
    const started: Started[] = [];

    const left = finishedSpotbugsRun(
      { ...plan, sources: [path.join(generated, 'G.java')], generatedRoots: [generated] },
      environment,
      { run: engineWriting({ findings: [] }, started) },
    );

    expect(left).toStrictEqual([]);
    expect(started).toHaveLength(0);
  });
});
