import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spotbugsPlanIn } from '../test-support/engine-writing.mts';
import {
  SPOTBUGS_ENGINE_SARIF,
  spotbugsOnEngine,
  startSpotbugsOnEngine,
} from './spotbugs-engine.mts';
import { EXCLUDE_FILE, spotbugsArgumentsFor } from './detectors/spotbugs-detectors.mts';
import { ON_ENGINE } from './spotbugs-patterns.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-engine-start-');

const environment = { NITPICKER_ENGINE: process.execPath, NITPICKER_SPOTBUGS_JVM: '1' };

function notStarting(): never {
  throw new Error('no such engine');
}

function engineResults(reportDir: string): unknown {
  const sarif = JSON.parse(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF), 'utf8'));
  return sarif.runs[0].results;
}

function failedNotice(reportDir: string): unknown {
  return JSON.parse(readFileSync(path.join(reportDir, 'engine-notice-spotbugs.json'), 'utf8'));
}

describe('an engine that cannot start', () => {
  it('hands the sequential SpotBugs run only its own detectors and writes a failure notice', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const added = spotbugsOnEngine(plan, environment, { run: notStarting });

    expect(existsSync(path.join(plan.reportDir, EXCLUDE_FILE))).toBe(true);
    expect(added).toStrictEqual(spotbugsArgumentsFor(plan.reportDir, ON_ENGINE));
    expect(failedNotice(plan.reportDir)).toMatchObject({ failed: true });
  });

  it('starts no SpotBugs by default and writes a failure notice', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const added = spotbugsOnEngine(plan, { NITPICKER_ENGINE: process.execPath }, { run: notStarting });

    expect(added).toStrictEqual([]);
    expect(existsSync(path.join(plan.reportDir, 'spotbugs.sarif'))).toBe(true);
    expect(failedNotice(plan.reportDir)).toMatchObject({ failed: true });
  });

  it('starts SpotBugs on its own detectors beside an engine that is already done', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const engine = startSpotbugsOnEngine(plan, environment, { run: notStarting });

    expect([engine?.arguments, engine?.alone, engine?.finish()]).toStrictEqual([
      spotbugsArgumentsFor(plan.reportDir, ON_ENGINE),
      false,
      true,
    ]);
    expect(failedNotice(plan.reportDir)).toMatchObject({ failed: true });
  });
});

describe('an engine that fails beside SpotBugs', () => {
  it('keeps SpotBugs to its own detectors and writes a failure notice when the engine fails', () => {
    const plan = spotbugsPlanIn(projectWith({}));
    const messages: string[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      run: () => ({ status: 3, stdout: '', stderr: 'broken' }),
      log: { write: (text) => messages.push(text) },
    });

    expect(engine?.arguments).toStrictEqual(spotbugsArgumentsFor(plan.reportDir, ON_ENGINE));
    expect(engine?.finish()).toBe(true);
    expect(engineResults(plan.reportDir)).toStrictEqual([]);
    expect(existsSync(path.join(plan.reportDir, EXCLUDE_FILE))).toBe(true);
    expect(failedNotice(plan.reportDir)).toMatchObject({
      failed: true,
      reason: 'the engine failed: broken',
    });
    expect(messages).toEqual([
      'nitpicker: the engine did not run its SpotBugs patterns, and SpotBugs does not run them: ' +
        'the engine failed: broken\n',
    ]);
  });

  it('runs the engine in its own process when no runner is given, and says when it fails', () => {
    const plan = spotbugsPlanIn(projectWith({}));
    const messages: string[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      log: { write: (text) => messages.push(text) },
    });

    expect(engine?.finish()).toBe(true);
    expect(failedNotice(plan.reportDir)).toMatchObject({ failed: true });
    expect(messages).toHaveLength(1);
  });
});
