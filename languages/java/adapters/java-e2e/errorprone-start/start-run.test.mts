import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  planKinds,
  removeFolders,
  startRunOf,
  type StartRun,
  withoutEngineDepartures,
} from './start-run.mts';

const runs: StartRun[] = [];

afterEach(() => {
  removeFolders(runs.splice(0));
});

function folder(name: string): string {
  return mkdtempSync(path.join(tmpdir(), `nitpicker-start-run-${name}-`));
}

function written(file: string, value: unknown): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, JSON.stringify(value));
}

const REPORT = {
  findings: [
    { tool: 'pmd', rule: 'X', path: 'A.java', location: { line: 1 }, message: 'pmd' },
    { tool: 'errorprone', rule: 'B', path: 'B.java', location: { line: 4 }, message: 'second' },
    { tool: 'errorprone', rule: 'A', path: 'A.java', location: { line: 2 }, message: 'first' },
  ],
};

describe('a start run', () => {
  it('reads a Maven run from the project and its Error Prone rows and notes', () => {
    const project = folder('project');
    const reportDirectory = folder('reports');
    written(path.join(project, 'app/target/nitpicker/errorprone-plan.json'), [{ plan: 'none' }]);
    written(path.join(project, 'lib/target/nitpicker/errorprone-plan.json'), [
      { plan: 'narrowed' },
      { plan: 'whole' },
    ]);
    written(path.join(project, 'app/target/nitpicker/errorprone.json'), { checks: 1 });
    mkdirSync(path.join(project, 'errorprone-plan.json'));
    written(path.join(reportDirectory, 'errorprone-plan.json'), [{ plan: 'gradle' }]);
    const run = startRunOf(
      { ...REPORT, runNotes: [{ message: 'Error Prone did not start.' }] },
      { build: { maven: 'mvn' }, project, reportDirectory },
    );
    runs.push(run);

    expect({ ...run, plans: planKinds(run) }).toEqual({
      plans: ['none', 'narrowed', 'whole'],
      reports: [{ checks: 1 }],
      rows: ['A A.java:2 first', 'B B.java:4 second'],
      notes: ['Error Prone did not start.'],
      folders: [project, reportDirectory],
    });
  });

  it('reads a Gradle run from the report folder and gives no notes when the report has none', () => {
    const project = folder('project');
    const reportDirectory = folder('reports');
    written(path.join(project, 'errorprone-plan.json'), [{ plan: 'maven' }]);
    written(path.join(reportDirectory, 'app/errorprone-plan.json'), [{ plan: 'whole' }]);
    const run = startRunOf(
      { findings: [] },
      { build: { gradle: 'gradle' }, project, reportDirectory },
    );
    runs.push(run);

    expect({ ...run, plans: planKinds(run) }).toEqual({
      plans: ['whole'],
      reports: [],
      rows: [],
      notes: [],
      folders: [project, reportDirectory],
    });
  });

  it('removes the folders of each run', () => {
    const project = folder('project');
    const reportDirectory = folder('reports');
    removeFolders([
      startRunOf({ findings: [] }, { build: { gradle: 'gradle' }, project, reportDirectory }),
    ]);

    expect([existsSync(project), existsSync(reportDirectory)]).toEqual([false, false]);
  });
});

describe('withoutEngineDepartures', () => {
  it('leaves out the throws-clause rows of InterruptedExceptionSwallowed and keeps its catch rows', () => {
    const declared =
      'InterruptedExceptionSwallowed src/A.java:3 This method can throw InterruptedException but declares that it ' +
      'throws Exception/Throwable.';
    const caught =
      'InterruptedExceptionSwallowed src/A.java:9 This catch block appears to be catching an explicitly declared ' +
      'InterruptedException as an Exception/Throwable and not handling the interruption separately.';

    expect(withoutEngineDepartures([declared, caught, 'MissingOverride src/B.java:2 x'])).toEqual([
      caught,
      'MissingOverride src/B.java:2 x',
    ]);
  });
});
