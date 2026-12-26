import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type CheckstyleRun,
  checkstyleRun,
  removeCheckstyleFolders,
  withProjectConfig,
} from './checkstyle-run.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] || 'gradle';
const FIXTURE = path.resolve(import.meta.dirname, '../../fixtures/spring-project');
const runs: CheckstyleRun[] = [];

describe.skipIf(!enabled)('Checkstyle in a default Gradle run', () => {
  afterAll(() => {
    removeCheckstyleFolders(runs);
  });

  it('fails when Checkstyle cannot load a project module', () => {
    const project = path.resolve(import.meta.dirname, '../../fixtures/gradle-project');
    const fixture = withProjectConfig({ fixture: project }, 'MemberName', ['NoSuchCheck']);
    expect(() => {
      runs.push(checkstyleRun({ gradle }, fixture, { ...process.env, NITPICKER_ENGINE: 'off' }));
    }).toThrow(/Unable to create Root Module|NoSuchCheck/u);
  }, 180_000);

  it('never starts: the engine reports the rows, and with the engine off a notice stands in for them', (context) => {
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
    expect(engine.rows).toHaveLength(76);
    expect(engine.notices).toEqual([]);
    expect(off.rows).toEqual([]);
    expect(off.notices).toHaveLength(1);
  }, 180_000);

  it.skipIf(findEngine(process.env) === undefined).each([
    ['never starts when the engine has every module', [], 'engine', 56],
    [
      'runs only the modules the engine lacks',
      ['FinalClass', 'HideUtilityClassConstructor'],
      'checkstyle',
      57,
    ],
  ])(
    'with a project config %s, and reports what Checkstyle alone reports',
    (_label, modules, ran, count) => {
      const fixture = withProjectConfig({ fixture: FIXTURE }, 'MagicNumber', modules);
      const split = checkstyleRun({ gradle }, fixture, process.env);
      runs.push(split);
      const alone = checkstyleRun({ gradle }, fixture, { ...process.env, NITPICKER_ENGINE: 'off' });
      runs.push(alone);

      expect(new Set(split.sets.map((set) => set.ran))).toEqual(new Set([ran]));
      expect(split.rows).toHaveLength(count);
      expect(split.rows.filter((row) => row.includes('MagicNumber'))).toEqual([]);
      expect(split.rows).toEqual(alone.rows);
      expect(alone.notices).toEqual([]);
    },
    180_000,
  );
});
