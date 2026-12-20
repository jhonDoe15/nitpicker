import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { PlanRecord } from './plan-record.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { NULL_AWAY } from '../engine-checks.mts';
import { ENGINE_REPORT } from '../engine-diagnostics.mts';
import { argumentFilesToCompile, errorProneOnEngine } from '../errorprone-engine.mts';
import { engineWriting } from '../../test-support/engine-writing.mts';
import { errorProneLayout, writeDemoSources } from '../../test-support/errorprone-layout.mts';
import { announceHandBacks, HAND_BACKS_SWITCH, HANDED_BACK_REASON } from './hand-back-plan.mts';
import { ENABLED_CHECKS, IMMUTABLE } from './runner-checks.mts';

const projectWith = useTempProjects('nitpicker-errorprone-hand-back-');
const IMMUTABLE_NAMED = [IMMUTABLE, 'ImmutableAnnotationChecker', 'ImmutableEnumChecker'];

function setup(...lines: readonly string[]) {
  const root = projectWith({});
  const { reportDir, javaHome, header } = errorProneLayout(root);
  const first = path.join(root, 'src/demo/A.java');
  const second = path.join(root, 'src/demo/B.java');
  writeDemoSources([first, second]);
  const argumentFile = path.join(reportDir, 'main.args');
  writeFileSync(argumentFile, [...header, ...lines, '--sources', first, second, ''].join('\n'));
  return {
    plan: { reportDir, argumentFiles: [argumentFile], javaHome },
    environment: { NITPICKER_ENGINE: process.execPath },
    first,
    second,
    argumentFile,
  };
}

function row(file: string, rule: string) {
  return { file, rule, line: 3, column: 24, message: `[${rule}] found` };
}

function marker(file: string, rule: string, message = '') {
  return { file, rule, line: 1, column: 1, message };
}

function reported(reportDir: string): string[] {
  const rows = listOf(parseJson(readFileSync(path.join(reportDir, ENGINE_REPORT), 'utf8')));
  return rows.map(
    (found) =>
      `${path.basename(String(fieldOf(found, 'file')))} ${String(fieldOf(found, 'message'))}`,
  );
}

function records(reportDir: string): unknown {
  return parseJson(readFileSync(path.join(reportDir, 'errorprone-plan.json'), 'utf8'));
}

describe('Error Prone and the files the engine hands back', () => {
  it('does not start Error Prone for them, names them, and drops only the rows it handed back', () => {
    const { plan, environment, first, second, argumentFile } = setup();
    const log: string[] = [];
    const findings = [
      row(first, 'SystemOut'),
      row(first, 'MisformattedTestData'),
      row(second, 'MisformattedTestData'),
      marker(first, '_HandBack', 'MisformattedTestData'),
      marker(first, '_MayReport'),
      marker(second, '_MayReport'),
    ];

    errorProneOnEngine(plan, environment, {
      run: engineWriting({ findings }),
      log: { write: (text: string) => log.push(text) },
    });

    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([]);
    expect(readFileSync(argumentFile, 'utf8')).not.toContain('--narrowed');
    expect(reported(plan.reportDir)).toStrictEqual([
      'A.java [SystemOut] found',
      'B.java [MisformattedTestData] found',
    ]);
    expect(records(plan.reportDir)).toStrictEqual([
      {
        set: 'main',
        plan: 'none',
        reason: HANDED_BACK_REASON,
        files: 0,
        of: 2,
        checks: [],
        handedBack: [{ file: first, checks: ['MisformattedTestData'] }],
      },
    ]);
    expect(log).toStrictEqual([
      'nitpicker: Error Prone does not compile main: the engine handed back 1 file for 1 check, ' +
        'which are not checked there\n',
    ]);
  });

  it('keeps the rows of a check Error Prone would crash on everywhere but the file it crashes on', () => {
    const { plan, environment, first, second } = setup();
    const findings = [
      row(first, 'StringConcatToTextBlock'),
      row(second, 'StringConcatToTextBlock'),
      marker(first, '_Crash', 'StringConcatToTextBlock'),
      marker(first, '_MayReport'),
      marker(second, '_MayReport'),
    ];

    errorProneOnEngine(plan, environment, { run: engineWriting({ findings }) });

    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([]);
    expect(reported(plan.reportDir)).toStrictEqual(['B.java [StringConcatToTextBlock] found']);
  });

  it('names a file the engine cannot read with every check', () => {
    const { plan, environment, first, second } = setup();
    const findings = [row(second, 'SystemOut'), marker(second, '_MayReport')];

    errorProneOnEngine(plan, environment, {
      run: engineWriting({ findings, syntaxErrorFiles: [first] }),
    });

    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([]);
    expect(reported(plan.reportDir)).toStrictEqual(['B.java [SystemOut] found']);
    const [record] = listOf(records(plan.reportDir));
    const [entry] = listOf(fieldOf(record, 'handedBack'));
    expect(fieldOf(entry, 'file')).toBe(first);
    expect(listOf(fieldOf(entry, 'checks'))).toStrictEqual(
      [...ENABLED_CHECKS.filter((check) => !IMMUTABLE_NAMED.includes(check)), NULL_AWAY].toSorted(),
    );
  });

  it('still compiles them when a check the project turns on starts Error Prone anyway', () => {
    const { plan, environment, first, argumentFile } = setup('--errorprone-flag=-Xep:Extra:WARN');
    const findings = [
      row(first, 'MisformattedTestData'),
      marker(first, '_HandBack', 'MisformattedTestData'),
      marker(first, '_MayReport'),
    ];

    errorProneOnEngine(plan, environment, { run: engineWriting({ findings }) });

    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([argumentFile]);
    const [record] = listOf(records(plan.reportDir));
    expect(fieldOf(record, 'plan')).toBe('narrowed');
    expect(listOf(fieldOf(record, 'checks'))).toStrictEqual(['Extra', 'MisformattedTestData']);
    expect(reported(plan.reportDir)).toStrictEqual([]);
  });

  it(`compiles them as before with ${HAND_BACKS_SWITCH}=compile`, () => {
    const { plan, environment, first, argumentFile } = setup();
    const findings = [
      row(first, 'MisformattedTestData'),
      marker(first, '_HandBack', 'MisformattedTestData'),
      marker(first, '_MayReport'),
    ];

    errorProneOnEngine(
      plan,
      { ...environment, [HAND_BACKS_SWITCH]: 'compile' },
      { run: engineWriting({ findings }) },
    );

    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([argumentFile]);
    expect(fieldOf(listOf(records(plan.reportDir))[0], 'plan')).toBe('narrowed');
  });
});

describe('the line for the files the engine handed back', () => {
  it('counts several files and checks', () => {
    const file = path.join(projectWith({}), 'main.args');
    const lines: string[] = [];
    const records: PlanRecord[] = [];
    const back = new Map([
      ['A.java', ['One', 'Two']],
      ['B.java', ['Two']],
    ]);
    announceHandBacks(
      file,
      { set: { head: [], sources: ['A.java', 'B.java'] }, name: 'main', back },
      {
        binary: 'engine',
        environment: {},
        launch: () => {
          throw new Error('not called');
        },
        javaHome: 'home',
        record: (record) => records.push(record),
        log: { write: (text) => lines.push(text) },
      },
    );
    expect(lines).toStrictEqual([
      'nitpicker: Error Prone does not compile main: the engine handed back 2 files for 2 checks, ' +
        'which are not checked there\n',
    ]);
    expect(records.map((record) => record.handedBack)).toStrictEqual([
      [
        { file: 'A.java', checks: ['One', 'Two'] },
        { file: 'B.java', checks: ['Two'] },
      ],
    ]);
  });
});
