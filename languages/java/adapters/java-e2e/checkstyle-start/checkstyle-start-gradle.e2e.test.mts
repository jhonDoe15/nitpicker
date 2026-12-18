import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { type CheckstyleRun, checkstyleRun, removeCheckstyleFolders } from './checkstyle-run.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] || 'gradle';
const FIXTURE = path.resolve(import.meta.dirname, '../../fixtures/spring-project');
const runs: CheckstyleRun[] = [];

describe.skipIf(!enabled)('Checkstyle in a default Gradle run of the Spring fixture', () => {
  afterAll(() => {
    removeCheckstyleFolders(runs);
  });

  it('never starts and reports the rows Checkstyle reports without the engine', (context) => {
    context.skip(
      findEngine(process.env) === undefined,
      'the engine binary is what keeps Checkstyle from starting, so there is nothing to check without it',
    );
    const engine = checkstyleRun({ gradle }, { fixture: FIXTURE }, process.env);
    runs.push(engine);
    const off = checkstyleRun(
      { gradle },
      { fixture: FIXTURE },
      { ...process.env, NITPICKER_ENGINE: 'off' },
    );
    runs.push(off);

    expect(engine.sets).toEqual([{ name: 'checkstyleMain', ran: 'engine' }]);
    expect(off.sets).toEqual([{ name: 'checkstyleMain', ran: 'checkstyle' }]);
    expect(off.rows).toHaveLength(76);
    expect(engine.rows).toEqual(off.rows);
  }, 180_000);
});
