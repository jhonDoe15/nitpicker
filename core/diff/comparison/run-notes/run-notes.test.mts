import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../finding-schema.mts';
import { RUN_NOTE_RULE, parseRunNotes, runNoteEntries } from './run-notes.mts';

describe('parseRunNotes', () => {
  it('keeps the notes of an analyzer report and leaves the field out when the report has none', () => {
    const runNotes = [{ tool: 'errorprone', message: 'Error Prone did not start.' }];

    expect(parseAnalyzerReport({ findings: [], runNotes }, 'java')).toEqual({
      findings: [],
      runNotes,
    });
    expect(parseAnalyzerReport({ findings: [] }, 'java')).toEqual({ findings: [] });
  });

  it.each([
    ['a list', {}, 'java runNotes must be an array'],
    ['objects', ['text'], 'java runNotes[0] must be an object'],
    ['a message', [{ tool: 'errorprone' }], 'java runNotes[0].message must be a non-empty string'],
    [
      'known fields',
      [{ tool: 't', message: 'm', path: 'a' }],
      'java runNotes[0].path is not a supported field',
    ],
  ])('needs %s', (_, value, message) => {
    expect(() => parseRunNotes(value, 'java runNotes')).toThrow(message);
  });
});

describe('runNoteEntries', () => {
  it('turns every report note into a report-level note of the snapshot, in analyzer order', () => {
    const reports = new Map([
      ['java', { runNotes: [{ tool: 'errorprone', message: 'first' }] }],
      ['eslint', {}],
      ['python', { runNotes: [{ tool: 'ruff', message: 'second' }] }],
    ]);

    expect(runNoteEntries(reports, 'head')).toEqual([
      { tool: 'errorprone', snapshot: 'head', rule: RUN_NOTE_RULE, path: '.', message: 'first' },
      { tool: 'ruff', snapshot: 'head', rule: RUN_NOTE_RULE, path: '.', message: 'second' },
    ]);
  });
});
