import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { engineFolders, engineWriting, type Started } from '../../test-support/engine-writing.mts';
import { spotbugsPlanOf, type SpotbugsEnginePlan } from '../spotbugs-engine.mts';
import { finishedSpotbugsRun } from '../test-support/finished-run.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-visible-');

function planIn(): SpotbugsEnginePlan {
  const root = projectWith({});
  const { reportDir, javaHome } = engineFolders(root);
  return {
    reportDir,
    sources: [path.join(root, 'src/p/A.java')],
    classpath: ['/lib/classes'],
    processorPath: [],
    runsProcessors: false,
    analyzeGenerated: false,
    javaHome,
  };
}

function engineArguments(plan: SpotbugsEnginePlan): readonly string[] {
  const started: Started[] = [];
  finishedSpotbugsRun(
    plan,
    { NITPICKER_ENGINE: process.execPath },
    { run: engineWriting({ findings: [] }, started) },
  );
  return started.flatMap((start) => start.argumentList);
}

function argumentsWith(plan: SpotbugsEnginePlan, view: readonly string[]): readonly string[] {
  return [
    '--files',
    path.join(plan.reportDir, 'spotbugs-engine-sources.txt'),
    '--rules',
    '_SpotBugs',
    '--classpath',
    path.join(plan.reportDir, 'spotbugs-engine-classpath.txt'),
    ...view,
    ...['--jdk', plan.javaHome],
    ...['--run', path.join(plan.reportDir, 'spotbugs-engine-run.json')],
    '--out',
    path.join(plan.reportDir, 'spotbugs-engine-report.json'),
  ];
}

describe('the SpotBugs view of the engine plan', () => {
  it('reads it from the plan only when the build writes it', () => {
    const base = { reportDir: '/r', javaHome: '/j' };
    const whole = {
      ...base,
      sources: [],
      classpath: [],
      classes: [],
      processorPath: [],
      runsProcessors: false,
      projectArguments: [],
      processorOutputs: [],
      generatedRoots: [],
      analyzeGenerated: false,
    };

    expect(spotbugsPlanOf(base)).toStrictEqual(whole);
    expect(spotbugsPlanOf({ ...base, auxiliary: [] })).toStrictEqual({ ...whole, auxiliary: [] });
    expect(spotbugsPlanOf({ ...base, auxiliary: ['/a'] })).toStrictEqual({
      ...whole,
      auxiliary: ['/a'],
    });
  });

  it('passes no flag when the plan does not list one', () => {
    const plan = planIn();

    expect(engineArguments(plan)).toStrictEqual(argumentsWith(plan, []));
    expect(existsSync(path.join(plan.reportDir, 'spotbugs-engine-visible.txt'))).toBe(false);
  });

  it('passes the flag with an empty file when the plan lists no entry', () => {
    const plan = { ...planIn(), auxiliary: [] };
    const visible = path.join(plan.reportDir, 'spotbugs-engine-visible.txt');

    expect(engineArguments(plan)).toStrictEqual(
      argumentsWith(plan, ['--spotbugs-classpath', visible]),
    );
    expect(readFileSync(visible, 'utf8')).toBe('');
  });

  it('passes the flag with the entries the plan lists', () => {
    const plan = { ...planIn(), auxiliary: ['/lib/a.jar', '/b/classes'] };
    const visible = path.join(plan.reportDir, 'spotbugs-engine-visible.txt');

    expect(engineArguments(plan)).toStrictEqual(
      argumentsWith(plan, ['--spotbugs-classpath', visible]),
    );
    expect(readFileSync(visible, 'utf8')).toBe('/lib/a.jar\n/b/classes');
  });
});
