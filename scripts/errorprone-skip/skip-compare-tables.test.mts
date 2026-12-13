import { describe, expect, it } from 'vitest';
import {
  compareFindings,
  differenceList,
  inSequence,
  outcomeOf,
  setTable,
  summary,
  timeOf,
  type SetResult,
} from './skip-compare-tables.mts';

const finding = (line: number, message = '[Check] text\n  more') => ({
  file: 'A.java',
  line,
  column: 3,
  message,
});

function result(overrides: Partial<SetResult>): SetResult {
  const cost = { wallMs: 2000, cpuMs: 3000, peakKb: 2048 };
  return {
    name: 'main',
    outcome: { kind: 'none', reason: 'the engine ran every check that can report there' },
    same: 0,
    missed: 0,
    extra: 0,
    differences: [],
    whole: cost,
    planned: { wallMs: 500, cpuMs: 600, peakKb: 1024 },
    ...overrides,
  };
}

describe('timeOf', () => {
  it('reads the macOS output', () => {
    const stderr =
      '       3.50 real         4.00 user         0.50 sys\n  209715200  maximum resident set size\n';
    expect(timeOf(stderr)).toEqual({ cpuMs: 4500, peakKb: 204800 });
  });

  it('reads the Linux output', () => {
    const stderr =
      '\tUser time (seconds): 1.50\n\tSystem time (seconds): 0.25\n\tMaximum resident set size (kbytes): 4096\n';
    expect(timeOf(stderr)).toEqual({ cpuMs: 1750, peakKb: 4096 });
  });

  it('gives no peak when time printed no memory line', () => {
    expect(timeOf('       3.50 real         4.00 user         0.50 sys\n')).toEqual({
      cpuMs: 4500,
      peakKb: 0,
    });
    expect(timeOf('\tUser time (seconds): 1.50\n\tSystem time (seconds): 0.25\n')).toEqual({
      cpuMs: 1750,
      peakKb: 0,
    });
  });

  it('gives zeros when time printed nothing', () => {
    expect(timeOf('warning: something')).toEqual({ cpuMs: 0, peakKb: 0 });
  });
});

describe('compareFindings', () => {
  it('counts same, missed and extra by position and first message line', () => {
    const compared = compareFindings(
      [finding(1), finding(2), finding(2)],
      [finding(1, '[Check] text'), finding(2), finding(9)],
    );
    expect(compared).toEqual({
      same: 2,
      missed: 1,
      extra: 1,
      differences: [
        { side: 'missed', finding: finding(2) },
        { side: 'extra', finding: finding(9) },
      ],
    });
  });
});

describe('outcomeOf', () => {
  it('names each outcome with its reason', () => {
    expect(
      outcomeOf(
        'nitpicker: Error Prone does not compile main: the engine ran every check that can report there\n',
      ),
    ).toEqual({
      kind: 'none',
      reason: 'the engine ran every check that can report there',
    });
    expect(
      outcomeOf(
        'nitpicker: Error Prone compiles 3 of 40 files of main for 2 checks the engine does not run: A, B\n',
      ).kind,
    ).toBe('narrowed');
    expect(
      outcomeOf('nitpicker: Error Prone compiles test whole: it runs annotation processors\n'),
    ).toEqual({
      kind: 'whole',
      reason: 'it runs annotation processors',
    });
    expect(
      outcomeOf(
        'nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: boom\n',
      ),
    ).toEqual({
      kind: 'whole',
      reason: 'boom',
    });
    expect(outcomeOf('')).toEqual({ kind: 'whole', reason: 'the engine step wrote no plan' });
  });
});

describe('tables', () => {
  it('adds time in sequence and keeps the largest memory', () => {
    expect(
      inSequence([
        { wallMs: 1, cpuMs: 2, peakKb: 5 },
        { wallMs: 3, cpuMs: 4, peakKb: 3 },
      ]),
    ).toEqual({ wallMs: 4, cpuMs: 6, peakKb: 5 });
  });

  it('ranks the reasons that keep source sets on Error Prone by whole-run time', () => {
    const slow = { kind: 'whole', reason: 'slow reason' } as const;
    const fast = { kind: 'whole', reason: 'fast reason' } as const;
    const text = summary('demo', [
      result({ outcome: fast, whole: { wallMs: 1000, cpuMs: 0, peakKb: 0 } }),
      result({ outcome: slow, whole: { wallMs: 9000, cpuMs: 0, peakKb: 0 } }),
      result({}),
    ]);
    expect(text).toBe(
      [
        '## demo',
        '',
        '| outcome | source sets | share |',
        '| --- | --- | --- |',
        '| none | 1 | 33% |',
        '| narrowed | 0 | 0% |',
        '| whole | 2 | 67% |',
        '',
        '| reason Error Prone still compiles | source sets | whole run wall s |',
        '| --- | --- | --- |',
        '| whole: slow reason | 1 | 9.0 |',
        '| whole: fast reason | 1 | 1.0 |',
        '',
        'Findings: same 0, missed 0, extra 0',
        '',
        '| Error Prone step | wall s | cpu s | peak MB |',
        '| --- | --- | --- | --- |',
        '| whole | 12.0 | 3.0 | 2 |',
        '| plan (engine and Error Prone) | 1.5 | 1.8 | 1 |',
      ].join('\n'),
    );
  });

  it('gives every outcome a zero share when there is no source set', () => {
    expect(summary('empty', [])).toBe(
      [
        '## empty',
        '',
        '| outcome | source sets | share |',
        '| --- | --- | --- |',
        '| none | 0 | 0% |',
        '| narrowed | 0 | 0% |',
        '| whole | 0 | 0% |',
        '',
        '| reason Error Prone still compiles | source sets | whole run wall s |',
        '| --- | --- | --- |',
        '',
        'Findings: same 0, missed 0, extra 0',
        '',
        '| Error Prone step | wall s | cpu s | peak MB |',
        '| --- | --- | --- | --- |',
        '| whole | 0.0 | 0.0 | 0 |',
        '| plan (engine and Error Prone) | 0.0 | 0.0 | 0 |',
      ].join('\n'),
    );
  });

  it('prints a row per source set and lists every difference', () => {
    const differing = result({
      name: 'test',
      missed: 1,
      differences: [{ side: 'missed', finding: finding(4) }],
    });
    expect(setTable([differing])).toBe(
      [
        '| source set | outcome | same | missed | extra | whole wall s | whole cpu s | whole MB |' +
          ' plan wall s | plan cpu s | plan MB |',
        '| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |',
        '| test | none: the engine ran every check that can report there | 0 | 1 | 0 | 2.0 | 3.0 |' +
          ' 2 | 0.5 | 0.6 | 1 |',
      ].join('\n'),
    );
    expect(differenceList([differing])).toBe('missed test A.java:4:3 [Check] text');
  });

  it('adds the call audit totals and lists each call that differs after the finding differences', () => {
    const call = finding(
      7,
      'differs: engine A.put(java.lang.Object); javac A.put(Ljava/lang/String;)V',
    );
    const counts = { compared: 4, matched: 2, differ: 1, unresolved: 1, unmatched: 0 };
    const audited = result({
      missed: 1,
      differences: [{ side: 'missed', finding: finding(4) }],
      audit: { ...counts, differing: [call] },
    });
    const text = summary('demo', [
      audited,
      result({ audit: { ...counts, differing: [] } }),
      result({}),
    ]);
    expect(text).toContain(
      'Findings: same 0, missed 1, extra 0\n\n' +
        'Call audit (2 source sets): compared 8, matched 4, differ 2, unresolved 2, unmatched 0\n\n',
    );
    expect(summary('plain', [result({})])).not.toContain('Call audit');
    expect(differenceList([audited])).toBe(
      'missed main A.java:4:3 [Check] text\n' +
        'call main A.java:7:3 differs: engine A.put(java.lang.Object); javac A.put(Ljava/lang/String;)V',
    );
  });
});
