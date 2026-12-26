import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { engineFamilyCalls, fakeEngine } from '../../test-support/fake-module-engine.mts';
import { errorProneLayout, writeDemoSources } from '../../test-support/errorprone-layout.mts';
import { engineLaunch } from '../../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../../shared/engine/module/module-launch.mts';
import { runStepsTogether } from '../../../../../shared/engine/module/engine-steps.mts';
import { ENGINE_REPORT } from '../engine-diagnostics.mts';
import { errorProneOnEngine, PLAN_RECORD } from '../errorprone-engine.mts';
import { errorProneFamilies } from './error-prone-steps.mts';

const projectWith = useTempProjects('nitpicker-errorprone-steps-');

function twoSets(root: string) {
  const { reportDir, javaHome, header } = errorProneLayout(root);
  const files = ['main', 'test'].map((name) => {
    const source = path.join(root, `src/${name}/A.java`);
    writeDemoSources([source]);
    const file = path.join(reportDir, `${name}.args`);
    writeFileSync(
      file,
      [...header, ...(name === 'test' ? ['--test-only'] : []), '--sources', source, ''].join('\n'),
    );
    return file;
  });
  return { reportDir, javaHome, argumentFiles: files };
}

describe('errorProneFamilies', () => {
  it('writes what errorProneOnEngine writes, with the calls of the source sets as families of a round', () => {
    const root = projectWith({});
    const plan = twoSets(root);
    const { binary, log } = fakeEngine(root);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const read = (name: string, from = plan) =>
      readFileSync(path.join(from.reportDir, name), 'utf8');
    const other = twoSets(projectWith({}));

    errorProneOnEngine(other, environment);
    const alone = [read(ENGINE_REPORT, other), read(PLAN_RECORD, other)];
    const { families, finish } = errorProneFamilies(plan, environment);
    expect(families).toHaveLength(2);
    expect(existsSync(path.join(plan.reportDir, ENGINE_REPORT))).toBe(false);
    runStepsTogether(families, { launch: moduleLaunch(engineLaunch({}, 'detached')) });
    finish();

    expect([read(ENGINE_REPORT), read(PLAN_RECORD)]).toStrictEqual(alone);
    expect(engineFamilyCalls(log).map((calls) => calls.join(','))).toStrictEqual([
      'java,java',
      'java,java',
    ]);
  });

  it('records every set as compiled whole when there is no engine, with no family', () => {
    const root = projectWith({});
    const plan = twoSets(root);

    const { families, finish } = errorProneFamilies(plan, { NITPICKER_ENGINE: 'off' });
    finish();

    expect(families).toStrictEqual([]);
    expect(JSON.parse(readFileSync(path.join(plan.reportDir, PLAN_RECORD), 'utf8'))).toHaveLength(
      2,
    );
    expect(existsSync(path.join(plan.reportDir, ENGINE_REPORT))).toBe(false);
  });

  it('answers a source set without sources with no diagnostics and records that nothing ran', () => {
    const root = projectWith({});
    const plan = twoSets(root);
    const { binary } = fakeEngine(root);
    const [file] = plan.argumentFiles;
    const emptied = readFileSync(file ?? '', 'utf8').replace(/--sources\n.*/su, '--sources\n');
    writeFileSync(file ?? '', emptied);

    const { families, finish } = errorProneFamilies(
      { ...plan, argumentFiles: [file ?? ''] },
      { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] },
    );
    runStepsTogether(families, { launch: moduleLaunch(engineLaunch({}, 'detached')) });
    finish();

    expect(JSON.parse(readFileSync(path.join(plan.reportDir, PLAN_RECORD), 'utf8'))).toStrictEqual([
      {
        set: 'main',
        plan: 'none',
        files: 0,
        of: 0,
        checks: [],
        reason: 'the engine ran every check that can report there',
      },
    ]);
  });
});
