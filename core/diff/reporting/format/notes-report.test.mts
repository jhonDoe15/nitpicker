import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { noteSectionLines, noteSummaryLines } from './notes.mts';
import { renderJunitReport } from '../junit.mts';
import { writeDiffReports } from '../reporters.mts';
import { renderSarifReport } from '../sarif.mts';
import { fieldAt, listOf } from '../../../../scripts/json/fields.mts';
import {
  NO_ENGINE_REASON,
  engineRunNotes,
  noticeFor,
} from '../../../../shared/engine/notices/engine-notices.mts';
import type { ReportData, ReportEntry } from '../../../../shared/values/findings.mts';
import { parseJson, textOf } from '../../../../shared/values/readers.mts';
import { finding } from '../test-support/report-builders.mts';
import { renderConsoleSummary, renderSnapshotConsole } from '../summary.mts';
import { textReport } from '../test-support/report-reading.mts';

const temporaryRoots: string[] = [];

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const NOTE = {
  tool: 'python',
  snapshot: 'base',
  rule: 'tests-failed',
  path: '.',
  message: 'pytest exited with 1: 2 failed',
};

const JAVA_NOTE = { ...NOTE, tool: 'java', message: 'Execution failed for task test' };

function report(notes: readonly ReportEntry[]): ReportData {
  return {
    summary: {
      requestedBaseRef: 'main',
      mergeBaseSha: 'abc',
      headSha: 'def',
      overallStatus: 'completed',
      newEnforceableFindings: 0,
      elapsedMs: 10,
      tools: [],
    },
    newFindings: [],
    resolvedFindings: [],
    unchangedFindings: [],
    changedMetrics: [],
    toolErrors: [],
    notes,
  };
}

describe('red-base notes in the reports', () => {
  it('lists a Notes section, one line per note', () => {
    expect(noteSectionLines([NOTE, JAVA_NOTE])).toEqual([
      '',
      'Notes:',
      'python (base): pytest exited with 1: 2 failed',
      'java (base): Execution failed for task test',
    ]);
  });

  it('adds nothing without notes', () => {
    expect({
      section: [noteSectionLines([]), noteSectionLines(undefined)],
      summary: [noteSummaryLines([]), noteSummaryLines(undefined)],
    }).toEqual({ section: [[], []], summary: [[], []] });
  });

  it('indents the continuation lines of a note under its first line', () => {
    const note = { ...NOTE, message: 'Tests fail on the base:\n  tests/a.py::test_x' };

    expect(noteSectionLines([note])).toEqual([
      '',
      'Notes:',
      'python (base): Tests fail on the base:',
      '    tests/a.py::test_x',
    ]);
  });

  it('names each tool once in the console note', () => {
    expect(noteSummaryLines([NOTE, NOTE, JAVA_NOTE])).toEqual([
      "Note: the project's tests fail on the base (python, java).",
      'Coverage, CRAP, mutation, slow-test and test-console results are unknown there, ' +
        'so only added files and edited lines are judged on them.',
    ]);
  });

  it('says the tests did not finish when the base build timed out', () => {
    const timedOut = { ...JAVA_NOTE, rule: 'tests-timed-out' };

    expect([noteSummaryLines([timedOut])[0], noteSummaryLines([timedOut, NOTE])[0]]).toEqual([
      "Note: the project's tests did not finish on the base (java).",
      "Note: the project's tests fail or did not finish on the base (java, python).",
    ]);
  });

  it('says the tests were not run when only the head has prepared test results', () => {
    const notRun = { ...JAVA_NOTE, tool: 'coverage', rule: 'tests-not-run-on-base' };

    expect([noteSummaryLines([notRun])[0], noteSummaryLines([notRun, NOTE])[0]]).toEqual([
      "Note: the project's tests were not run on the base (coverage).",
      "Note: the project's tests fail on the base (coverage, python).",
    ]);
  });

  it('says what counts as new when the change removes tests, as the removal note puts it', () => {
    const message = 'The change removes tests: results in the files they import count as new.';
    const removed = { tool: 'nitpicker', snapshot: 'head', rule: 'tests-removed', message };

    expect(noteSummaryLines([NOTE, removed])).toEqual([
      "Note: the project's tests fail on the base (python).",
      message,
    ]);
  });

  it('keeps a red-base report green and lists the note in text and console output', () => {
    const text = textReport(report([NOTE]));
    const summary = renderConsoleSummary(report([NOTE]), { color: false, details: false });

    expect(text.split('\n').slice(-4)).toEqual([
      '',
      'Notes:',
      'python (base): pytest exited with 1: 2 failed',
      '',
    ]);
    expect(summary.split('\n')).toEqual([
      '',
      'Quality gate summary',
      '✓ No new enforceable violations',
      ...noteSummaryLines([NOTE]),
      'Full diagnostics: reports/quality/diff/combined/report.txt',
      '',
    ]);
  });

  it('puts the notes in the JUnit output without failing the suite', () => {
    const xml = renderJunitReport(report([NOTE, JAVA_NOTE]));

    expect(xml.split('\n')).toEqual([
      '<?xml version="1.0" encoding="UTF-8"?>',
      '<testsuite name="quality.diff" tests="1" failures="0" errors="0" time="0.010">',
      '  <testcase classname="quality.diff" name="framework" time="0"></testcase>',
      '  <system-out>Notes:',
      'python (base): pytest exited with 1: 2 failed',
      'java (base): Execution failed for task test</system-out>',
      '</testsuite>',
      '',
    ]);
  });

  it('puts the notes in the SARIF output as note-level notifications', () => {
    const [run] = listOf(fieldAt(parseJson(renderSarifReport(report([NOTE, JAVA_NOTE]))), 'runs'));

    expect(fieldAt(run, 'invocations')).toEqual([
      {
        executionSuccessful: true,
        toolExecutionNotifications: [
          { level: 'note', message: { text: 'python (base): pytest exited with 1: 2 failed' } },
          { level: 'note', message: { text: 'java (base): Execution failed for task test' } },
        ],
      },
    ]);
  });

  it('writes notes.json, empty when the base is green', () => {
    const outputRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-notes-'));
    temporaryRoots.push(outputRoot);

    writeDiffReports(outputRoot, report([NOTE]));
    const withNote = parseJson(readFileSync(path.join(outputRoot, 'notes.json'), 'utf8'));
    writeDiffReports(outputRoot, report([]));
    const without = parseJson(readFileSync(path.join(outputRoot, 'notes.json'), 'utf8'));

    expect({ withNote, without }).toEqual({ withNote: [NOTE], without: [] });
  });

  it('keeps the note, the baseline state and the source root together in the SARIF files', () => {
    const outputRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-notes-sarif-'));
    temporaryRoots.push(outputRoot);
    const held = finding({
      rule: 'file-size',
      identity: 'size',
      ratchet: { key: 'size', value: 7 },
      heldAtBase: 7,
    });

    writeDiffReports(
      outputRoot,
      { ...report([NOTE]), newFindings: [finding()], unchangedFindings: [held] },
      { projectPath: 'packages/app' },
    );
    const read = (name: string): unknown =>
      fieldAt(parseJson(readFileSync(path.join(outputRoot, name), 'utf8')), 'runs', 0);
    const summarize = (run: unknown): object => ({
      results: listOf(fieldAt(run, 'results')).map((result) => {
        const artifactLocation = fieldAt(
          result,
          'locations',
          0,
          'physicalLocation',
          'artifactLocation',
        );
        return [
          fieldAt(result, 'baselineState'),
          fieldAt(artifactLocation, 'uriBaseId'),
          textOf(fieldAt(artifactLocation, 'uri')).split('/').slice(0, 2).join('/'),
        ];
      }),
      notifications: fieldAt(run, 'invocations', 0, 'toolExecutionNotifications'),
    });
    const note = {
      level: 'note',
      message: { text: 'python (base): pytest exited with 1: 2 failed' },
    };

    expect({
      comparison: summarize(read('report.sarif')),
      baseline: summarize(read('report-baseline.sarif')),
    }).toEqual({
      comparison: {
        results: [['new', '%SRCROOT%', 'packages/app']],
        notifications: [note],
      },
      baseline: {
        results: [
          ['new', '%SRCROOT%', 'packages/app'],
          ['unchanged', '%SRCROOT%', 'packages/app'],
        ],
        notifications: [note],
      },
    });
  });
});

describe('a note about a rule that crashed on the base', () => {
  it('is not summarized as failing tests', () => {
    expect(noteSummaryLines([{ ...NOTE, rule: 'rule-crashed' }])).toEqual([]);
  });
});

describe('a note that code was not checked', () => {
  const note = {
    ...JAVA_NOTE,
    snapshot: 'head',
    rule: 'run-note',
    message: 'Not checked: the top build.',
  };

  it('is shown once in the console summary, beside other run notes that are not', () => {
    const notes = [note, { ...note, snapshot: 'base' }, { ...note, message: 'A quiet note.' }];

    expect(noteSummaryLines(notes)).toEqual(['Not checked: the top build.']);
  });

  it('is shown in the console summary of a snapshot', () => {
    const { summary, toolErrors } = report([]);
    const options = { color: false, details: false };
    const rendered = renderSnapshotConsole(
      { summary, toolErrors, findings: [], notes: [note] },
      options,
    );

    expect(rendered.split('\n').filter((line) => line.startsWith('Not checked'))).toEqual([
      'Not checked: the top build.',
    ]);
  });
});

describe('the notes of a run without the engine', () => {
  function notesFor(unchecked: string, reason: string): ReportEntry[] {
    const step = { step: unchecked, tool: 'java', label: 'another tool', unchecked };
    return engineRunNotes([noticeFor(step, reason)]).map((note) => ({
      ...note,
      snapshot: 'head',
      rule: 'run-note',
      path: '.',
    }));
  }

  it('become one line of the console summary that names every check that did not run', () => {
    const copies = notesFor('The copy-paste search', NO_ENGINE_REASON);
    const notes = [
      ...copies,
      ...copies,
      ...notesFor("nitpicker's PMD rules", NO_ENGINE_REASON),
      ...notesFor('The Checkstyle checks', 'the engine cannot read the classes of the JDK'),
    ];

    expect(noteSummaryLines(notes)).toEqual([
      "Not checked: the copy-paste search; nitpicker's PMD rules, because the engine is off " +
        '(NITPICKER_ENGINE=off) or has no binary for this platform.',
    ]);
  });
});
