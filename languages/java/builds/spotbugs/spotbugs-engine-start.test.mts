import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spotbugsPlanIn } from '../test-support/engine-writing.mts';
import { spotbugsOnEngine, startSpotbugsOnEngine } from './spotbugs-engine.mts';
import { DROPPED_EXCLUDE_FILE, spotbugsDroppedArguments } from './detectors/spotbugs-detectors.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-engine-start-');

const environment = { NITPICKER_ENGINE: process.execPath };

function notStarting(): never {
  throw new Error('no such engine');
}

describe('an engine that cannot start', () => {
  it('hands the sequential SpotBugs run the deliberate drops', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const added = spotbugsOnEngine(plan, environment, { run: notStarting });

    expect(existsSync(path.join(plan.reportDir, DROPPED_EXCLUDE_FILE))).toBe(true);
    expect(added).toStrictEqual(spotbugsDroppedArguments(plan.reportDir));
  });

  it('leaves SpotBugs alone, falling back to the deliberate drops', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const engine = startSpotbugsOnEngine(plan, environment, { run: notStarting });

    expect([engine?.arguments, engine?.alone, engine?.finish()]).toStrictEqual([[], true, false]);
    expect(existsSync(path.join(plan.reportDir, DROPPED_EXCLUDE_FILE))).toBe(true);
    expect(engine?.fallback).toStrictEqual(spotbugsDroppedArguments(plan.reportDir));
  });
});
