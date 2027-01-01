import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { runNoteEntries } from '../../../../../core/diff/comparison/run-notes/run-notes.mts';
import { renderSnapshotConsole } from '../../../../../core/diff/reporting/summary.mts';
import { errorPronePlanNotes } from './plan-notes.mts';

const roots: string[] = [];

function reportRoot(records: unknown): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-plan-notes-'));
  roots.push(root);
  writeFileSync(path.join(root, 'errorprone-plan.json'), JSON.stringify(records));
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('errorPronePlanNotes', () => {
  it('says per source set whether Error Prone started and why', () => {
    const root = reportRoot([
      {
        set: 'main',
        plan: 'none',
        reason: 'the engine ran every check that can report there',
        files: 0,
        of: 12,
        checks: [],
      },
      {
        set: 'test',
        plan: 'narrowed',
        reason: 'FormatString, MissingFail',
        files: 3,
        of: 40,
        checks: ['FormatString', 'MissingFail'],
      },
      { set: 'it', plan: 'whole', reason: 'no engine.', files: 5, of: 5, checks: ['*'] },
    ]);

    expect(errorPronePlanNotes([{ dir: 'app', reportRoot: root }])).toEqual([
      {
        tool: 'errorprone',
        message:
          'Error Prone did not start for main of module app: the engine ran every check that can report there.',
      },
      {
        tool: 'errorprone',
        message:
          'Error Prone compiled 3 of 40 files of test of module app for 2 checks the engine does not run: ' +
          'FormatString, MissingFail.',
      },
      {
        tool: 'errorprone',
        message: 'Error Prone compiled all 5 files of it of module app: no engine.',
      },
    ]);
  });

  it('names the project, shortens long check lists and skips empty sets and odd records', () => {
    const checks = Array.from({ length: 12 }, (_, index) => `Check${String(index)}`);
    const root = reportRoot([
      { set: 'main', plan: 'narrowed', reason: '', files: 1, of: 2, checks },
      { set: 'test', plan: 'none', reason: 'nothing', files: 0, of: 0, checks: [] },
      { set: 'it', plan: 'whole', reason: 'no engine', files: 0, of: 0, checks: ['*'] },
      { plan: 'none', reason: 'no set', files: 0, of: 3, checks: [] },
      { set: 'odd', plan: 'narrowed', reason: '', files: 1, of: 3, checks: [] },
    ]);

    expect(errorPronePlanNotes([{ dir: '', reportRoot: root }])).toEqual([
      {
        tool: 'errorprone',
        message:
          'Error Prone compiled 1 of 2 files of main of the project for 12 checks the engine does not run: ' +
          'Check0, Check1, Check2, Check3, Check4, Check5, Check6, Check7, Check8, Check9 and 2 more.',
      },
    ]);
  });

  it('names the planned checks when Error Prone ran more of them', () => {
    const checks = ['CheckReturnValue', 'ReturnValueIgnored'];
    const planned = ['CheckReturnValue'];
    const root = reportRoot([
      { set: 'main', plan: 'narrowed', reason: '', files: 3, of: 538, checks, planned },
    ]);

    expect(errorPronePlanNotes([{ dir: 'core', reportRoot: root }])).toEqual([
      {
        tool: 'errorprone',
        message:
          'Error Prone compiled 3 of 538 files of main of module core for 2 checks the engine does not run: ' +
          'CheckReturnValue, ReturnValueIgnored. The engine planned only CheckReturnValue; ' +
          'no level flags keep only those checks.',
      },
    ]);
  });

  it('names the files the engine handed back, relative to the project, with their checks', () => {
    const handedBack = Array.from({ length: 11 }, (_, index) => ({
      file: path.join('/repo/core/src', `F${String(index)}.java`),
      checks: index === 0 ? ['FormatString', 'MissingFail'] : ['MissingFail'],
    }));
    const root = reportRoot([
      {
        set: 'main',
        plan: 'none',
        reason: 'handed back',
        files: 0,
        of: 40,
        checks: [],
        handedBack,
      },
    ]);

    const [note] = errorPronePlanNotes([{ dir: 'core', reportRoot: root }], '/repo');

    expect(note?.message).toBe(
      'Not checked: Error Prone did not start for main of module core. ' +
        'The engine cannot check 11 of its files exactly for ' +
        'the checks named, so those checks were not run there: core/src/F0.java (FormatString, MissingFail), ' +
        `${handedBack
          .slice(1, 10)
          .map((_, index) => `core/src/F${String(index + 1)}.java (MissingFail)`)
          .join(', ')} and 1 more.`,
    );
  });

  it('limits each handed-back file to ten check names', () => {
    const checks = Array.from({ length: 11 }, (_, index) => `Check${String(index)}`);
    const root = reportRoot([
      {
        set: 'main',
        plan: 'none',
        files: 0,
        of: 1,
        handedBack: [{ file: 'A.java', checks }],
      },
    ]);

    expect(errorPronePlanNotes([{ dir: '.', reportRoot: root }])).toEqual([
      {
        tool: 'errorprone',
        message:
          'Not checked: Error Prone did not start for main of the project. ' +
          'The engine cannot check 1 of its files exactly for the checks named, ' +
          'so those checks were not run there: A.java (' +
          'Check0, Check1, Check2, Check3, Check4, Check5, Check6, Check7, Check8, Check9 and 1 more).',
      },
    ]);
  });

  it('keeps the file names as given without a project folder and shows a missing file as empty', () => {
    const root = reportRoot([
      {
        set: 'main',
        plan: 'none',
        reason: 'handed back',
        files: 0,
        of: 2,
        checks: [],
        handedBack: [{ file: 'core/src/A.java', checks: ['MissingFail'] }, { checks: [] }],
      },
    ]);

    expect(errorPronePlanNotes([{ dir: 'core', reportRoot: root }])).toEqual([
      {
        tool: 'errorprone',
        message:
          'Not checked: Error Prone did not start for main of module core. ' +
          'The engine cannot check 2 of its files exactly for ' +
          'the checks named, so those checks were not run there: core/src/A.java (MissingFail),  ().',
      },
    ]);
  });

  it('puts only the hand-back that did not start Error Prone in the console summary', () => {
    const root = reportRoot([
      {
        set: 'main',
        plan: 'none',
        reason: 'handed back',
        files: 0,
        of: 2,
        checks: [],
        handedBack: [{ file: '/repo/core/src/A.java', checks: ['MissingFail'] }],
      },
      { set: 'test', plan: 'none', reason: 'the engine ran every check', files: 0, of: 4 },
    ]);
    const runNotes = errorPronePlanNotes([{ dir: 'core', reportRoot: root }], '/repo');
    const notes = runNoteEntries(new Map([['java', { runNotes }]]), 'head');

    const rendered = renderSnapshotConsole(
      { summary: {}, toolErrors: [], findings: [], notes },
      { color: false, details: false },
    );

    expect(rendered.split('\n').filter((line) => line.includes('Error Prone'))).toEqual([
      'Not checked: Error Prone did not start for main of module core. The engine cannot check 1 of its files ' +
        'exactly for the checks named, so those checks were not run there: core/src/A.java (MissingFail).',
    ]);
  });

  it('reads a missing reason as empty and skips a plan it does not know', () => {
    const root = reportRoot([
      { set: 'main', plan: 'none', files: 0, of: 4, checks: [] },
      { set: 'test', plan: 'partial', reason: 'unknown plan', files: 1, of: 4, checks: [] },
    ]);

    expect(errorPronePlanNotes([{ dir: '.', reportRoot: root }])).toEqual([
      { tool: 'errorprone', message: 'Error Prone did not start for main of the project: .' },
    ]);
  });

  it('says so when a plan file cannot be read', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-plan-notes-'));
    roots.push(root);
    writeFileSync(path.join(root, 'errorprone-plan.json'), '[{"set":');

    const notes = errorPronePlanNotes([{ dir: 'app', reportRoot: root }]);

    expect(notes.map(({ tool }) => tool)).toEqual(['errorprone']);
    expect(notes.map(({ message }) => message).join('\n')).toMatch(
      /^The Error Prone plan of module app could not be read: .+\.$/u,
    );
  });

  it('gives no note for a module without a plan file', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-plan-notes-'));
    roots.push(root);

    expect(errorPronePlanNotes([{ dir: 'app', reportRoot: root }])).toEqual([]);
  });
});
