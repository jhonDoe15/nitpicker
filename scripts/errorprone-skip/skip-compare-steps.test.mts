import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { ENGINE_REPORT } from '../../languages/java/builds/errorprone/engine-diagnostics.mts';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import {
  argumentFilesIn,
  callAuditIn,
  compareSet,
  findingsIn,
  optionsOf,
  resultLines,
  succeeded,
  timeFlag,
  type SetSteps,
} from './skip-compare-steps.mts';
import type { CallAudit, Cost, SetResult } from './skip-compare-tables.mts';

const projectWith = useTempProjects('nitpicker-skip-compare-');
const USAGE =
  'usage: skip-compare.mts --java <java> --work <dir> [--json <results.jsonl>] ' +
  '[--tools <Error Prone class path>] <project> <args file or folder>...';
const WHOLE_COST: Cost = { wallMs: 10, cpuMs: 20, peakKb: 30 };
const ENGINE_COST: Cost = { wallMs: 1, cpuMs: 2, peakKb: 40 };
const REST_COST: Cost = { wallMs: 3, cpuMs: 4, peakKb: 5 };
const NONE_LOG = 'nitpicker: Error Prone does not compile main: every check ran\n';
const WHOLE_LOG = 'nitpicker: Error Prone compiles main whole: it runs annotation processors\n';

function finding(line: number) {
  return { file: 'A.java', line, column: 3, message: `[Check] at ${String(line)}` };
}

describe('optionsOf', () => {
  it('reads every option and keeps the project and entries in order', () => {
    expect(
      optionsOf(
        [
          '--work',
          '/w',
          'demo',
          '--java',
          '/j/bin/java',
          'a.args',
          '--json',
          '/o.jsonl',
          'b',
          '--tools',
          '/ep',
        ],
        '/home',
      ),
    ).toEqual({
      java: '/j/bin/java',
      work: '/w',
      results: '/o.jsonl',
      tools: '/ep',
      project: 'demo',
      entries: ['a.args', 'b'],
    });
  });

  it('takes java from JAVA_HOME and writes the results next to the work', () => {
    expect(optionsOf(['--work', '/w', 'demo', 'a.args'], '/home')).toEqual({
      java: path.join('/home', 'bin', 'java'),
      work: '/w',
      results: path.join('/w', 'results.jsonl'),
      tools: '',
      project: 'demo',
      entries: ['a.args'],
    });
    expect(optionsOf(['--work', '/w', 'demo', 'a.args'], undefined).java).toBe(
      path.join('bin', 'java'),
    );
  });

  it('names the usage when the work folder, the project or the entries are missing', () => {
    expect(() => optionsOf(['demo', 'a.args'], '/home')).toThrow(USAGE);
    expect(() => optionsOf(['--work', '/w'], '/home')).toThrow(USAGE);
    expect(() => optionsOf(['--work', '/w', 'demo'], '/home')).toThrow(USAGE);
  });
});

describe('running steps', () => {
  it('picks the time flag of each platform', () => {
    expect([timeFlag('darwin'), timeFlag('linux')]).toEqual(['-l', '-v']);
  });

  it('passes a run that exited with 0 and names a failed one with the end of its stderr', () => {
    const run = { status: 0, stdout: 'out', stderr: '' };
    expect(succeeded(run, 'javac')).toBe(run);
    const failed = { status: 1, stdout: '', stderr: `${'x'.repeat(5000)}cause` };
    expect(() => succeeded(failed, 'javac')).toThrow(
      new Error(`javac failed: ${'x'.repeat(3995)}cause`),
    );
    expect(() => succeeded({ status: undefined, stdout: '', stderr: 'gone' }, 'javac')).toThrow(
      new Error('javac failed: gone'),
    );
  });
});

describe('reading the inputs and reports', () => {
  it('lists the arguments files of a folder in name order, or the file itself', () => {
    const root = projectWith({ 'b.args': '', 'a.args': '', 'notes.txt': '', 'one.args': '' });
    expect(argumentFilesIn(root)).toEqual(
      ['a.args', 'b.args', 'one.args'].map((name) => path.join(root, name)),
    );
    expect(argumentFilesIn(path.join(root, 'one.args'))).toEqual([path.join(root, 'one.args')]);
  });

  it('reads the findings of a report and none from a report that was not written', () => {
    const root = projectWith({ 'report.json': JSON.stringify([finding(4)]) });
    expect(findingsIn(path.join(root, 'report.json'))).toEqual([finding(4)]);
    expect(findingsIn(path.join(root, 'missing.json'))).toEqual([]);
  });
});

function stepsWith(log: string, left: readonly string[], ran: string[]): SetSteps {
  return {
    errorProne: (report, files) => {
      ran.push(`${path.basename(report)} ${files.map((file) => path.basename(file)).join(' ')}`);
      const rows = path.basename(report) === 'whole.json' ? [finding(1), finding(2)] : [finding(3)];
      writeFileSync(report, JSON.stringify(rows));
      return path.basename(report) === 'whole.json' ? WHOLE_COST : REST_COST;
    },
    engine: (folder) => {
      writeFileSync(path.join(folder, ENGINE_REPORT), JSON.stringify([finding(1)]));
      return { log, costs: [ENGINE_COST] };
    },
    toCompile: () => [...left],
  };
}

describe('compareSet', () => {
  it('runs Error Prone on what the engine step leaves and compares both sides', () => {
    const root = projectWith({ 'in/main.args': 'A.java\n' });
    const folder = path.join(root, 'work', '0');
    const ran: string[] = [];

    const result = compareSet(
      stepsWith(WHOLE_LOG, ['left.args'], ran),
      path.join(root, 'in', 'main.args'),
      folder,
    );

    expect(ran).toEqual(['whole.json main.args', 'planned.json left.args']);
    expect(readFileSync(path.join(folder, 'main.args'), 'utf8')).toBe('A.java\n');
    expect(result).toEqual<SetResult>({
      name: 'main',
      outcome: { kind: 'whole', reason: 'it runs annotation processors' },
      same: 1,
      missed: 1,
      extra: 1,
      differences: [
        { side: 'missed', finding: finding(2) },
        { side: 'extra', finding: finding(3) },
      ],
      whole: WHOLE_COST,
      planned: { wallMs: 4, cpuMs: 6, peakKb: 40 },
    });
  });

  it('skips Error Prone when the engine step leaves no file', () => {
    const root = projectWith({ 'main.args': '' });
    mkdirSync(path.join(root, 'work'));
    const ran: string[] = [];

    const result = compareSet(
      stepsWith(NONE_LOG, [], ran),
      path.join(root, 'main.args'),
      path.join(root, 'work', '0'),
    );

    expect(ran).toEqual(['whole.json main.args']);
    expect(result).toEqual<SetResult>({
      name: 'main',
      outcome: { kind: 'none', reason: 'every check ran' },
      same: 1,
      missed: 1,
      extra: 0,
      differences: [{ side: 'missed', finding: finding(2) }],
      whole: WHOLE_COST,
      planned: ENGINE_COST,
    });
  });
});

const DIFFERING_CALL = {
  file: 'A.java',
  line: 7,
  column: 9,
  message: 'differs: engine A.put(java.lang.Object); javac A.put(Ljava/lang/String;)V',
};
const AUDIT: CallAudit = {
  compared: 4,
  matched: 2,
  differ: 1,
  unresolved: 1,
  unmatched: 0,
  differing: [DIFFERING_CALL],
};

describe('call audit', () => {
  it('reads the counts and only the rows of calls that differ', () => {
    const unresolved = { ...DIFFERING_CALL, line: 8, message: 'unresolved: no instruction' };
    const root = projectWith({
      'audit.json': JSON.stringify({
        findings: [
          { rule: '_CallAudit', ...DIFFERING_CALL },
          { rule: '_CallAudit', ...unresolved },
        ],
        callAudit: { compared: 4, matched: 2, differ: 1, unresolved: 1, unmatched: 0 },
      }),
    });
    expect(callAuditIn(path.join(root, 'audit.json'))).toEqual(AUDIT);
  });

  it('counts zero for what a report without audit counts leaves out', () => {
    const root = projectWith({ 'audit.json': '{"callAudit":{"compared":2}}' });

    expect(callAuditIn(path.join(root, 'audit.json'))).toEqual({
      compared: 2,
      matched: 0,
      differ: 0,
      unresolved: 0,
      unmatched: 0,
      differing: [],
    });
  });

  it('puts the audit of the original arguments file into the row, outside the planned cost', () => {
    const root = projectWith({ 'main.args': 'A.java\n' });
    const audited: string[] = [];
    const steps: SetSteps = {
      ...stepsWith(NONE_LOG, [], []),
      audit: (_folder, file) => {
        audited.push(file);
        return AUDIT;
      },
    };

    const result = compareSet(steps, path.join(root, 'main.args'), path.join(root, 'work', '0'));

    expect(audited).toEqual([path.join(root, 'main.args')]);
    expect(result.audit).toEqual(AUDIT);
    expect(result.planned).toEqual(ENGINE_COST);
  });

  it('leaves the audit out of a row whose source set has no class files of its own', () => {
    const root = projectWith({ 'main.args': '' });
    const steps: SetSteps = { ...stepsWith(NONE_LOG, [], []), audit: () => undefined };

    const result = compareSet(steps, path.join(root, 'main.args'), path.join(root, 'work', '0'));

    expect(result).not.toHaveProperty('audit');
  });
});

describe('resultLines', () => {
  it('writes one JSON line per source set with its project', () => {
    const result: SetResult = {
      name: 'main',
      outcome: { kind: 'none', reason: 'every check ran' },
      same: 0,
      missed: 0,
      extra: 0,
      differences: [],
      whole: WHOLE_COST,
      planned: ENGINE_COST,
    };
    expect(resultLines('demo', [result, { ...result, name: 'test' }])).toBe(
      `${JSON.stringify({ project: 'demo', ...result })}\n` +
        `${JSON.stringify({ project: 'demo', ...result, name: 'test' })}\n`,
    );
  });
});
