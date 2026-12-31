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
const gradle = process.env['NITPICKER_GRADLE'] || 'gradle';
const FIXTURE = path.resolve(import.meta.dirname, '../../fixtures/spring-project');
const runs: StartRun[] = [];
const GRADLE_ENGINE_NOTICES = [
  engineOffNotice("nitpicker's Checkstyle checks that run on the engine", 'Checkstyle'),
  engineOffNotice('The copy-paste search', 'PMD CPD'),
  engineOffNotice("nitpicker's PMD rules that run on the engine", 'PMD'),
  engineOffNotice('The SpotBugs patterns that run on the engine', 'SpotBugs'),
  engineOffNotice('The Spring architecture rules', 'ArchUnit'),
  engineOffNotice(
    'Conditions that the code before them decides (decided-condition)',
    'another solver',
  ),
  engineOffNotice(
    'The parts of shorter-condition, integer-slip and near-duplicate that need a solver',
    'another solver',
  ),
  engineOffNotice(
    'The structure metrics (method size, nesting, complexity and the CRAP check)',
    'StructureMetrics',
  ),
  ...DESIGN_ENGINE_NOTICES,
];

describe.skipIf(!enabled)('a default Gradle run of the Spring fixture', () => {
  afterAll(() => {
    removeFolders(runs);
  });

  it('starts no Error Prone and reports what Error Prone reports without the engine', (context) => {
    skipWithoutEngine(context, process.env);
    const engine = errorProneRun({ gradle }, FIXTURE, process.env);
    const off = errorProneRun({ gradle }, FIXTURE, { ...process.env, NITPICKER_ENGINE: 'off' });
    runs.push(engine, off);

    expect(planKinds(engine)).toEqual(['none']);
    expect(engine.reports).toEqual([[]]);
    expect(engine.notes).toEqual([
      'Error Prone did not start for main of the project: the engine ran every check that can report there.',
    ]);
    const [errorProneNotes, engineNotices] = byErrorProne(off.notes);
    expect(engineNotices.toSorted()).toEqual(GRADLE_ENGINE_NOTICES.toSorted());
    expect(errorProneNotes).toEqual([
      expect.stringMatching(
        /^Error Prone compiled all \d+ files of main of the project: no engine\.$/u,
      ),
    ]);
    expect(engine.rows).toEqual(withoutEngineDepartures(off.rows));
  }, 180_000);
});
