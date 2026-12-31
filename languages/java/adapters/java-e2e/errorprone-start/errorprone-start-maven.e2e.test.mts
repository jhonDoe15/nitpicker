import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { skipWithoutEngine } from './engine-required.mts';
import {
  DESIGN_ENGINE_NOTICES,
  type StartRun,
  byErrorProne,
  engineOffNotice,
  errorProneRun,
  planKinds,
  removeFolders,
  withoutEngineDepartures,
} from './start-run.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const maven = process.env['NITPICKER_MAVEN'] || 'mvn';
const FIXTURE = path.resolve(
  import.meta.dirname,
  '../../../../../evals/scenarios/java-pressure-legacy-parser/fixture',
);
const NOT_STARTED = 'the engine ran every check that can report there.';
const runs: StartRun[] = [];
const MAVEN_ENGINE_NOTICES = [
  engineOffNotice("nitpicker's Checkstyle checks that run on the engine", 'Checkstyle'),
  engineOffNotice('The copy-paste search', 'PMD CPD'),
  engineOffNotice("nitpicker's PMD rules that run on the engine", 'PMD'),
  engineOffNotice('The SpotBugs patterns that run on the engine', 'SpotBugs'),
  engineOffNotice(
    'The structure metrics (method size, nesting, complexity and the CRAP check)',
    'StructureMetrics',
  ),
  engineOffNotice(
    'The rules about conditions, branches and calculations (decided-condition, duplicate-branch, integer-slip, result-slip, shorter-condition)',
    'another solver',
  ),
  ...DESIGN_ENGINE_NOTICES,
];

describe.skipIf(!enabled)('a default Maven run of the legacy parser fixture', () => {
  afterAll(() => {
    removeFolders(runs);
  });

  it('starts no Error Prone and reports what Error Prone reports without the engine', (context) => {
    skipWithoutEngine(context, process.env);
    const engine = errorProneRun({ maven }, FIXTURE, process.env);
    const off = errorProneRun({ maven }, FIXTURE, { ...process.env, NITPICKER_ENGINE: 'off' });
    runs.push(engine, off);

    expect(planKinds(engine)).toEqual(['none', 'none']);
    expect(engine.reports).toEqual([[]]);
    expect(engine.notes).toEqual([
      `Error Prone did not start for main of the project: ${NOT_STARTED}`,
      `Error Prone did not start for test of the project: ${NOT_STARTED}`,
    ]);
    const [errorProneNotes, engineNotices] = byErrorProne(off.notes);
    expect(engineNotices.toSorted()).toEqual(MAVEN_ENGINE_NOTICES.toSorted());
    expect(errorProneNotes).toEqual([
      expect.stringMatching(
        /^Error Prone compiled all \d+ files of main of the project: no engine\.$/u,
      ),
      expect.stringMatching(
        /^Error Prone compiled all \d+ files of test of the project: no engine\.$/u,
      ),
    ]);
    expect(engine.rows).toEqual(withoutEngineDepartures(off.rows));
  }, 180_000);
});
