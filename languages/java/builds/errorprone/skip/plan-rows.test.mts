import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { argumentSetOf } from '../engine-arguments.mts';
import { narrowedPlan } from './narrowed-flags.mts';
import { runnerLevels } from '../options/runner-levels.mts';
import { planRecord } from './plan-record.mts';
import {
  crashesOf,
  handBackOf,
  joinedHandBacks,
  keptRows,
  lombokRewriteNotes,
  lombokRewritesOf,
  mayReportOf,
  recompiledHandBacks,
  withoutCrashed,
} from './plan-rows.mts';

const projectWith = useTempProjects('nitpicker-errorprone-rows-');

function sourceSet() {
  const root = projectWith({
    'A.java': 'class A {}',
    'B.java': 'class B {}',
    'quiet/C.java': 'class C {}',
    'quiet/lombok.config': 'lombok.addSuppressWarnings = false\n',
  });
  const sources = ['A.java', 'B.java', 'quiet/C.java'].map((name) => path.join(root, name));
  return argumentSetOf(['--sources', ...sources, ''].join('\n'));
}

describe('keptRows', () => {
  it('keeps the unswitchable check only outside the files Error Prone compiles, and drops Lombok checks there', () => {
    const set = sourceSet();
    const [a = '', b = '', c = ''] = set.sources;
    const row = (file: string, rule: string) => ({
      file,
      rule,
      line: 1,
      column: 1,
      message: `[${rule}] x`,
    });
    const rows = [
      row(a, 'UnicodeDirectionalityCharacters'),
      row(b, 'UnicodeDirectionalityCharacters'),
      row(c, 'MissingBraces'),
      row(c, 'SystemOut'),
    ];

    const plan = { kind: 'narrowed', files: [a, b], checks: ['SystemOut'] } as const;
    const context = { set, plan, lombokOff: ['MissingBraces'], excluded: () => false };

    expect(keptRows(rows, { ...context, plan: { ...plan, files: [a] } })).toStrictEqual([
      rows[1],
      rows[3],
    ]);
    expect(keptRows(rows, { ...context, plan: { ...plan, files: [a, c] } })).toStrictEqual([
      rows[1],
    ]);
    expect(
      keptRows(rows, { ...context, excluded: (file) => file === b, plan: { kind: 'none' } }),
    ).toStrictEqual([rows[0], rows[3]]);
  });
});

describe('keptRows of a grown plan', () => {
  it('leaves a check that shares a name with a planned check to Error Prone only on the compiled files', () => {
    const set = sourceSet();
    const [a = '', b = ''] = set.sources;
    const row = (file: string) => ({
      file,
      rule: 'ReturnValueIgnored',
      line: 1,
      column: 1,
      message: '[ReturnValueIgnored] x',
    });
    const wanted = runnerLevels([], { lombokUnsuppressed: false, immutableInReach: true });
    const asked = { kind: 'narrowed', files: [a], checks: ['CheckReturnValue'] } as const;
    const { plan } = narrowedPlan([], asked, wanted ?? new Map());
    const context = { set, plan, lombokOff: [], excluded: () => false };

    expect(plan).toStrictEqual({ ...asked, checks: ['CheckReturnValue', 'ReturnValueIgnored'] });
    expect(keptRows([row(a), row(b)], context)).toStrictEqual([row(b)]);
  });
});

describe('handBackOf', () => {
  it('reads the checks the engine leaves to Error Prone per file, apart from the may-report answer', () => {
    const report = {
      findings: [
        { file: '/a/A.java', line: 1, column: 1, rule: '_HandBack', message: 'RestrictedApi' },
        { file: '/a/A.java', line: 1, column: 1, rule: '_MayReport', message: 'DeeplyNested' },
        { file: '/a/B.java', line: 1, column: 1, rule: '_MayReport', message: '' },
        {
          file: '/a/B.java',
          line: 3,
          column: 5,
          rule: 'RestrictedApi',
          message: '[RestrictedApi] x',
        },
      ],
    };

    expect(handBackOf(report)).toStrictEqual(new Map([['/a/A.java', ['RestrictedApi']]]));
    expect(mayReportOf(report)).toStrictEqual(
      new Map([
        ['/a/A.java', ['DeeplyNested']],
        ['/a/B.java', []],
      ]),
    );
  });

  it('joins two hand-back maps without repeating a check', () => {
    const first = new Map([['/a/A.java', ['SystemOut']]]);
    const second = new Map([
      ['/a/A.java', ['RestrictedApi', 'SystemOut']],
      ['/a/B.java', ['RestrictedApi']],
    ]);

    expect(joinedHandBacks(first, second)).toStrictEqual(
      new Map([
        ['/a/A.java', ['SystemOut', 'RestrictedApi']],
        ['/a/B.java', ['RestrictedApi']],
      ]),
    );
  });
});

describe('crashesOf', () => {
  it('reads the checks Error Prone crashes on per file and drops their rows everywhere in the set', () => {
    const report = {
      findings: [
        {
          file: '/a/A.java',
          line: 1,
          column: 1,
          rule: '_Crash',
          message: 'AnnotationPosition,StringConcatToTextBlock',
        },
        {
          file: '/a/B.java',
          line: 1,
          column: 1,
          rule: '_Crash',
          message: 'StringConcatToTextBlock',
        },
        {
          file: '/a/skipped/E.java',
          line: 1,
          column: 1,
          rule: '_Crash',
          message: 'MissingOverride',
        },
      ],
    };
    const run = ['AnnotationPosition', 'MissingOverride', 'StringConcatToTextBlock'];
    const passes = {
      unsuppressed: new Set(['/a/B.java', '/a/D.java']),
      lombokOff: ['StringConcatToTextBlock'],
      excluded: (file: string) => file.includes('/skipped/'),
    };
    const crashes = crashesOf(report, run, passes);
    const rows = [
      { file: '/a/C.java', rule: 'AnnotationPosition' },
      { file: '/a/C.java', rule: 'MissingOverride' },
      { file: '/a/C.java', rule: 'StringConcatToTextBlock' },
      { file: '/a/D.java', rule: 'AnnotationPosition' },
    ];

    expect(crashes).toStrictEqual(
      new Map([['/a/A.java', ['AnnotationPosition', 'StringConcatToTextBlock']]]),
    );
    expect(withoutCrashed(rows, crashes, passes.unsuppressed)).toStrictEqual([rows[1], rows[3]]);
  });
});

describe('recompiledHandBacks', () => {
  const row = (file: string, rule: string, message: string) => ({
    file,
    rule,
    line: 1,
    column: 1,
    message,
  });
  const suggested = row(
    'A.java',
    'StaticMockMember',
    "[StaticMockMember] x\n  Did you mean 'Runnable a;'?",
  );
  const plain = row('B.java', 'TruthAssertExpected', '[TruthAssertExpected] x');
  const other = row('C.java', 'SystemOut', "[SystemOut] x\n  Did you mean 'y'?");

  it('hands back nothing when javac warnings cannot fail the recompile', () => {
    const set = argumentSetOf(['--project-arg=-Xlint:none', '--sources', 'A.java', ''].join('\n'));

    expect(recompiledHandBacks(set, [suggested, plain, other])).toStrictEqual(new Map());
  });

  it.each(['-Werror', '-Xlint:all', '-Xlint'])(
    'hands back the suggestions of recompiled checks when javac warnings decide them (%s)',
    (argument) => {
      const set = argumentSetOf(
        [`--project-arg=${argument}`, '--sources', 'A.java', ''].join('\n'),
      );

      expect(recompiledHandBacks(set, [suggested, plain, other])).toStrictEqual(
        new Map([['A.java', ['StaticMockMember']]]),
      );
    },
  );
});

describe('lombokRewritesOf', () => {
  it('hands back every check run for the files with a Lombok rewrite row, and only those', () => {
    const row = (file: string, rule: string, message = '') => ({
      file,
      line: 1,
      column: 1,
      rule,
      message,
    });
    const report = {
      findings: [
        row('/a/A.java', '_LombokRewrite', 'ExtensionMethod'),
        row('/a/B.java', '_MayReport', ''),
        row('/a/C.java', '_LombokRewrite', 'Helper'),
      ],
    };

    expect(lombokRewritesOf(report, ['SystemOut', 'MissingBraces'])).toStrictEqual(
      new Map([
        ['/a/A.java', ['SystemOut', 'MissingBraces']],
        ['/a/C.java', ['SystemOut', 'MissingBraces']],
      ]),
    );
    expect(lombokRewriteNotes(report)).toStrictEqual(['ExtensionMethod', 'Helper']);
    expect(lombokRewritesOf({ findings: [] }, ['SystemOut'])).toStrictEqual(new Map());
  });
});

describe('planRecord', () => {
  const set = { head: [], sources: ['A.java', 'B.java'] };
  const plan = { kind: 'narrowed', files: ['A.java'], checks: ['Two', 'One'] } as const;
  const narrowed = {
    set: 'main',
    plan: 'narrowed',
    reason: 'One, Two',
    files: 1,
    of: 2,
    checks: ['One', 'Two'],
  };

  it('names the sorted checks of a narrowed plan, and nothing planned when it kept what was asked', () => {
    expect(planRecord('main', set, { plan })).toStrictEqual(narrowed);
    expect(
      planRecord('main', set, { plan, asked: { ...plan, checks: ['Two', 'One'] } }),
    ).toStrictEqual(narrowed);
    expect(planRecord('main', set, { plan, asked: { kind: 'none' } })).toStrictEqual(narrowed);
  });

  it('names the asked checks when the run keeps more', () => {
    expect(planRecord('main', set, { plan, asked: { ...plan, checks: ['Two'] } })).toStrictEqual({
      ...narrowed,
      planned: ['Two'],
    });
  });

  it('records a plan with nothing to compile', () => {
    expect(planRecord('main', set, { plan: { kind: 'none' } })).toStrictEqual({
      set: 'main',
      plan: 'none',
      reason: 'the engine ran every check that can report there',
      files: 0,
      of: 2,
      checks: [],
    });
  });
});
