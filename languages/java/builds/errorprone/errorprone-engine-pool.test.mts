import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import type { EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { ENGINE_REPORT } from './engine-diagnostics.mts';
import {
  errorProneOnEngine,
  PLAN_RECORD,
  type ErrorProneEnginePlan,
} from './errorprone-engine.mts';
import { poolWidth } from './engine-sets.mts';
import { javaReportWith } from '../../../../shared/engine/report/test-support/written-report.mts';

const projectWith = useTempProjects('nitpicker-errorprone-pool-');
const SETS = ['main', 'test', 'integration'];
const SLOW_MS = 600;
const GIB = 1024 ** 3;
const TWO_AT_ONCE = [
  ...['start main', 'start test', 'wait main'],
  ...['start integration', 'wait test', 'wait integration'],
];

type Sets = {
  readonly root: string;
  readonly plan: ErrorProneEnginePlan;
  readonly source: string;
};

// One project with a source file and an arguments file per named source set.
function setsOf(names: readonly string[]): Sets {
  const root = projectWith({});
  const reportDir = path.join(root, 'report');
  const javaHome = path.join(root, 'jdk');
  const source = path.join(root, 'src/demo/A.java');
  for (const directory of [reportDir, path.join(javaHome, 'jmods'), path.dirname(source)]) {
    mkdirSync(directory, { recursive: true });
  }
  writeFileSync(source, 'package demo;\nclass A {\n\tvoid run() { System.out.println(); }\n}\n');
  const argumentFiles = names.map((name) => path.join(reportDir, `${name}.args`));
  for (const file of argumentFiles) {
    writeFileSync(
      file,
      ['-classpath', '/lib.jar', '--release=17', '--sources', source, ''].join('\n'),
    );
  }
  return { root, plan: { reportDir, argumentFiles, javaHome }, source };
}

function setOf(argumentList: readonly string[]): string {
  return path.basename(argumentList.at(-1) ?? '').split('.')[0] ?? '';
}

function reportOf(source: string, set: string): string {
  const row = {
    file: source,
    rule: 'SystemOut',
    line: 3,
    column: 24,
    message: `[SystemOut] ${set}`,
  };
  return JSON.stringify(javaReportWith({ findings: [row] }));
}

// An engine whose main set is the slowest, so the other sets finish first. Each call appends its
// start and end to a trace file.
function slowMainEngine({ root, source }: Sets): Record<string, string> {
  const engine = path.join(root, 'engine.js');
  const trace = path.join(root, 'trace.txt');
  writeFileSync(
    engine,
    [
      `#!${process.execPath}`,
      "const { appendFileSync, writeFileSync } = require('node:fs');",
      'const out = process.argv.at(-1);',
      "const set = require('node:path').basename(out).split('.')[0];",
      `appendFileSync(${JSON.stringify(trace)}, 'start ' + set + '\\n');`,
      'setTimeout(() => {',
      `  const row = { file: ${JSON.stringify(source)}, rule: 'SystemOut', line: 3, column: 24, message: '[SystemOut] ' + set };`,
      '  writeFileSync(out, JSON.stringify({ schemaVersion: 1, findings: [row], handBacks: [] }));',
      `  appendFileSync(${JSON.stringify(trace)}, 'end ' + set + '\\n');`,
      `}, set === 'main' ? ${String(SLOW_MS)} : 0);`,
    ].join('\n'),
  );
  chmodSync(engine, 0o755);
  return { NITPICKER_ENGINE: engine };
}

function outputsOf({ reportDir }: ErrorProneEnginePlan): readonly string[] {
  return [ENGINE_REPORT, PLAN_RECORD].map((name) =>
    readFileSync(path.join(reportDir, name), 'utf8'),
  );
}

function messagesOf({ reportDir }: ErrorProneEnginePlan): unknown[] {
  return listOf(parseJson(readFileSync(path.join(reportDir, ENGINE_REPORT), 'utf8'))).map((row) =>
    fieldOf(row, 'message'),
  );
}

function recordsOf({ reportDir }: ErrorProneEnginePlan): (readonly [unknown, unknown])[] {
  const records = parseJson(readFileSync(path.join(reportDir, PLAN_RECORD), 'utf8'));
  return listOf(records).map(
    (record) => [fieldOf(record, 'set'), fieldOf(record, 'plan')] as const,
  );
}

describe('errorProneOnEngine with several source sets', () => {
  it('runs the engine calls at once and writes them in arguments-file order when they finish out of order', () => {
    const sets = setsOf(SETS);
    const environment = slowMainEngine(sets);
    const notes: string[] = [];
    const written = sets.plan.argumentFiles.map((file) => readFileSync(file, 'utf8'));

    errorProneOnEngine(sets.plan, environment, {
      cpus: 16,
      oneProcess: 'off',
      log: { write: (text: string) => notes.push(text) },
    });
    const pooled = outputsOf(sets.plan);
    const trace = readFileSync(path.join(sets.root, 'trace.txt'), 'utf8').trim().split('\n');
    // The run narrows each arguments file; the serial run starts again from the files the build wrote.
    for (const [index, file] of sets.plan.argumentFiles.entries()) {
      writeFileSync(file, written[index] ?? '');
    }
    const serialNotes: string[] = [];
    errorProneOnEngine(sets.plan, environment, {
      cpus: 1,
      oneProcess: 'off',
      log: { write: (text: string) => serialNotes.push(text) },
    });

    // Every set started while the slow main set was still running, and main ended last.
    expect(
      trace.slice(0, trace.indexOf('end main')).filter((line) => line.startsWith('start')),
    ).toHaveLength(SETS.length);
    expect(trace.at(-1)).toBe('end main');
    expect(messagesOf(sets.plan)).toStrictEqual(SETS.map((set) => `[SystemOut] ${set}`));
    expect(recordsOf(sets.plan).map(([set]) => set)).toStrictEqual(SETS);
    expect(pooled).toStrictEqual(outputsOf(sets.plan));
    expect(notes).toStrictEqual(serialNotes);
  });

  it('starts at most half the cores, or what memory allows, at once, and the next set only after the first one is collected', () => {
    const sets = setsOf(SETS);
    const events: string[] = [];
    const launch: EngineLaunch = (argumentList) => {
      const set = setOf(argumentList);
      events.push(`start ${set}`);
      return () => {
        events.push(`wait ${set}`);
        writeFileSync(argumentList.at(-1) ?? '', reportOf(sets.source, set));
        return { status: 0, stdout: '', stderr: '' };
      };
    };

    const written = sets.plan.argumentFiles.map((file) => readFileSync(file, 'utf8'));
    errorProneOnEngine(sets.plan, { NITPICKER_ENGINE: process.execPath }, { launch, cpus: 4 });
    const cpuBound = events.splice(0);
    for (const [index, file] of sets.plan.argumentFiles.entries()) {
      writeFileSync(file, written[index] ?? '');
    }
    errorProneOnEngine(
      sets.plan,
      { NITPICKER_ENGINE: process.execPath },
      { launch, cpus: 16, memory: 1.2 * GIB },
    );

    expect(cpuBound).toStrictEqual(TWO_AT_ONCE);
    expect(events).toStrictEqual(TWO_AT_ONCE);
    expect(messagesOf(sets.plan)).toStrictEqual(SETS.map((set) => `[SystemOut] ${set}`));
  });

  it('bounds the calls at once by the memory of one tool slot as well as by half the cores', () => {
    expect(poolWidth(3, { cpus: 16, memory: 64 * GIB })).toBe(3);
    expect(poolWidth(8, { cpus: 16, memory: 16 * GIB })).toBe(4);
    expect(poolWidth(8, { cpus: 4, memory: 64 * GIB })).toBe(2);
    expect(poolWidth(8, { cpus: 16, memory: GIB })).toBe(2);
    expect(poolWidth(8, { cpus: 16, memory: GIB / 4 })).toBe(1);
  });

  it('falls back to Error Prone for a set whose call fails or whose arguments file is gone, the others still report', () => {
    const sets = setsOf(['main', 'test', 'integration']);
    const gone = path.join(sets.plan.reportDir, 'gone.args');
    const plan = { ...sets.plan, argumentFiles: [...sets.plan.argumentFiles, gone] };
    const notes: string[] = [];
    const launch: EngineLaunch = (argumentList) => () => {
      const set = setOf(argumentList);
      if (set === 'test') {
        return { status: 1, stdout: '', stderr: 'boom\n' };
      }
      writeFileSync(argumentList.at(-1) ?? '', reportOf(sets.source, set));
      return { status: 0, stdout: '', stderr: '' };
    };

    errorProneOnEngine(
      plan,
      { NITPICKER_ENGINE: process.execPath },
      {
        launch,
        cpus: 8,
        log: { write: (text: string) => notes.push(text) },
      },
    );

    expect(messagesOf(plan)).toStrictEqual(['[SystemOut] main', '[SystemOut] integration']);
    expect(recordsOf(plan)).toStrictEqual([
      ['main', 'none'],
      ['test', 'whole'],
      ['integration', 'none'],
      ['gone', 'whole'],
    ]);
    const fallback =
      'nitpicker: the engine did not run its Error Prone checks, Error Prone runs them';
    expect(notes.filter((note) => note.startsWith(fallback))).toStrictEqual([
      `${fallback}: boom\n`,
      `${fallback}: ENOENT: no such file or directory, open '${gone}'\n`,
    ]);
  });

  it('sends every set to one java-module process, and a set the engine hands back goes to Error Prone whole', () => {
    const sets = setsOf(SETS);
    const requests: unknown[] = [];
    const launch: EngineLaunch = (argumentList) => () => {
      const file = argumentList[argumentList.indexOf('java-module') + 1] ?? '';
      const request = parseJson(readFileSync(file, 'utf8'));
      requests.push(request);
      const families = listOf(fieldOf(request, 'families'));
      for (const family of families) {
        const out = listOf(fieldOf(family, 'arguments')).at(-1);
        writeFileSync(String(out), reportOf(sets.source, setOf([String(out)])));
      }
      const stopped = { name: 'family-1', command: 'java', status: 3, reason: 'cannot answer' };
      writeFileSync(String(fieldOf(request, 'handBack')), JSON.stringify({ families: [stopped] }));
      return { status: 0, stdout: '', stderr: '' };
    };

    errorProneOnEngine(
      sets.plan,
      { NITPICKER_ENGINE: process.execPath },
      { launch, oneProcess: 'on', cpus: 4 },
    );

    expect(requests).toHaveLength(1);
    expect(messagesOf(sets.plan)).toStrictEqual(['[SystemOut] main', '[SystemOut] integration']);
    expect(recordsOf(sets.plan)).toStrictEqual([
      ['main', 'none'],
      ['test', 'whole'],
      ['integration', 'none'],
    ]);
  });
});
