import { tmpdir } from 'node:os';
import { describe, expect, it } from 'vitest';
import { comparison, runOf } from './compare.mts';

const MEASURED = { asked: ['nitpickerJava'], seconds: 2, megabytes: 300 };
const OWN = { ...MEASURED, asked: ['nitpickerAnswer'] };

function run(
  findings: readonly object[],
  notes: readonly string[] = [],
  errors: readonly object[] = [],
  measured = MEASURED,
) {
  const summary = { notes: notes.map((message) => ({ message })), toolErrors: errors };
  return runOf(JSON.stringify(summary), { 'findings.json': JSON.stringify(findings) }, measured);
}

function ownRun(findings: readonly object[], notes: readonly string[] = []) {
  return run(findings, notes, [], OWN);
}

const FINDING = { tool: 'pmd', rule: 'R', path: 'a/A.java', identity: 'i', message: 'm' };
const LINE = '["pmd","R","a/A.java","i","m",null,null]';

describe('the comparison of a project checked both ways', () => {
  it('finds no difference between report folders of different runs', () => {
    const temporary = `${tmpdir()}/nitpicker-run-`;
    const tasks = run([{ ...FINDING, message: `see /p/build/nitpicker-1a/x ${temporary}1a/y` }]);
    const own = ownRun([{ ...FINDING, message: `see /p/build/nitpicker-2b/x ${temporary}2b/y` }]);

    expect(comparison(tasks, own)).toEqual({
      text:
        'Gradle tasks: 1 findings, 2.0 s, 300 MB at most\n' +
        'Own runner: 1 findings, 2.0 s, 300 MB at most\nNo differences',
      exit: 0,
    });
  });

  it('keeps apart projects whose names start like a run folder', () => {
    const at = (path: string) => [{ ...FINDING, path }];

    expect(
      comparison(run(at('nitpicker-api/A.java')), ownRun(at('nitpicker-core/A.java'))).exit,
    ).toBe(1);
  });

  it('counts a finding reported twice by one side only', () => {
    const { text, exit } = comparison(run([FINDING, FINDING]), ownRun([FINDING]));

    expect(text.split('\n').slice(2)).toEqual([`findings, Gradle tasks only: findings ${LINE}`]);
    expect(exit).toBe(1);
  });

  it('compares nothing when the Gradle tasks checked both runs', () => {
    const note = 'The Gradle tasks checked this project, although X is set: a reason';

    expect(comparison(run([]), ownRun([], [note])).exit).toBe(2);
  });

  it('does not call two failed runs a match', () => {
    const failed = run([], [], [{ tool: 'java', headline: 'broken' }]);
    const failedOwn = run([], [], [{ tool: 'java', headline: 'broken' }], OWN);
    expect(comparison(failed, failedOwn)).toEqual({
      text:
        'Gradle tasks: 0 findings, 2.0 s, 300 MB at most\n' +
        'Own runner: 0 findings, 2.0 s, 300 MB at most\n' +
        'Both runs failed the same way\n["java","broken"]',
      exit: 2,
    });
  });

  it('tells the new findings of a comparison from the resolved ones', () => {
    const one = JSON.stringify([FINDING]);
    const added = runOf('{}', { 'new-findings.json': one }, MEASURED);
    const gone = runOf('{}', { 'resolved-findings.json': one }, OWN);

    expect(comparison(added, gone).exit).toBe(1);
  });

  it('keeps the error of a run that was refused', () => {
    const refused = runOf('{"error":"no"}', {}, MEASURED);

    expect(comparison(refused, refused).exit).toBe(2);
  });

  it('tells apart findings on different lines and metrics with different values', () => {
    const moved = comparison(
      run([{ ...FINDING, location: { line: 1 } }]),
      ownRun([{ ...FINDING, location: { line: 9 } }]),
    );
    const metric = (headValue: number) => ({
      'changed-metrics.json': `[{"headValue":${String(headValue)}}]`,
    });
    const changed = comparison(runOf('{}', metric(1), MEASURED), runOf('{}', metric(2), OWN));

    expect([moved.exit, changed.exit]).toEqual([1, 1]);
  });

  it.each([
    [
      'nitpicker printed no result (signal SIGKILL)',
      runOf('', {}, { ...OWN, ended: 'signal SIGKILL' }),
    ],
    ['nitpicker found nothing to check', runOf('{"noChanges":true}', {}, OWN)],
    ['nitpicker found nothing to check', runOf('{"skippedAll":true}', {}, OWN)],
    ['The own runner never ran: it needs a Gradle project with the java preset', run([])],
    [
      'The own run also used the Gradle tasks, for the base or a part of the project',
      run([], [], [], { ...MEASURED, asked: ['nitpickerAnswer', 'nitpickerJava'] }),
    ],
  ])('compares nothing: %s', (reason, own) => {
    const { text, exit } = comparison(run([]), own);

    expect([text.split('\n')[2], exit]).toEqual([reason, 2]);
  });

  it('compares nothing without the Gradle tasks', () => {
    const { exit } = comparison(ownRun([]), ownRun([]));

    expect(exit).toBe(2);
  });

  it('keeps the message of runs that failed before any Gradle build', () => {
    const early = runOf('{"error":"no config"}', {}, { ...MEASURED, asked: [] });

    expect(comparison(early, early).text.split('\n').slice(2)).toEqual([
      'Both runs failed the same way',
      'no config',
    ]);
  });
});
