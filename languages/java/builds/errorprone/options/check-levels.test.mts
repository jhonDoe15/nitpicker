import { describe, expect, it } from 'vitest';
import {
  ALL_ERRORS_AS_WARNINGS,
  checkLevels,
  checksNamed,
  type CheckLevels,
} from './check-levels.mts';
import { narrowedPlan, narrowedRun } from '../skip/narrowed-flags.mts';
import { lombokOff, runnerLevels } from './runner-levels.mts';

const SHOWN = [
  'FallThrough',
  'AnnotationPosition',
  'Immutable',
  'ImmutableEnumChecker',
  'SystemOut',
  'UnicodeDirectionalityCharacters',
  'RequireExplicitNullMarking',
  'FormatString',
  'FloggerFormatString',
];

function shown(levels: CheckLevels | undefined): Record<string, string | undefined> | undefined {
  return levels === undefined
    ? undefined
    : Object.fromEntries(
        SHOWN.flatMap((check) => (levels.has(check) ? [[check, levels.get(check)]] : [])),
      );
}

const DEFAULTS = {
  FallThrough: 'WARNING',
  Immutable: 'ERROR',
  ImmutableEnumChecker: 'WARNING',
  UnicodeDirectionalityCharacters: 'ERROR',
  RequireExplicitNullMarking: 'SUGGESTION',
  FormatString: 'ERROR',
  FloggerFormatString: 'ERROR',
};

describe('checkLevels', () => {
  it.each([
    [[], 499, DEFAULTS],
    [
      ['-Xep:Immutable:OFF'],
      496,
      { ...DEFAULTS, Immutable: undefined, ImmutableEnumChecker: undefined },
    ],
    [
      ['-Xep:FormatString:OFF'],
      497,
      { ...DEFAULTS, FormatString: undefined, FloggerFormatString: undefined },
    ],
    [
      ['-Xep:SystemOut:ERROR', ALL_ERRORS_AS_WARNINGS],
      500,
      {
        ...DEFAULTS,
        Immutable: 'WARNING',
        SystemOut: 'WARNING',
        FormatString: 'WARNING',
        FloggerFormatString: 'WARNING',
      },
    ],
    [
      [ALL_ERRORS_AS_WARNINGS, '-Xep:SystemOut:ERROR'],
      500,
      {
        ...DEFAULTS,
        Immutable: 'WARNING',
        SystemOut: 'ERROR',
        FormatString: 'WARNING',
        FloggerFormatString: 'WARNING',
      },
    ],
    [
      ['-Xep:AnnotationPosition:WARN', '-XepDisableAllChecks'],
      1,
      { UnicodeDirectionalityCharacters: 'ERROR' },
    ],
    [
      ['-Xep:FallThrough:OFF', '-XepAllDisabledChecksAsWarnings'],
      644,
      { ...DEFAULTS, AnnotationPosition: 'WARNING', SystemOut: 'WARNING' },
    ],
    [
      ['-XepDisableAllWarnings'],
      188,
      { ...DEFAULTS, FallThrough: undefined, ImmutableEnumChecker: undefined },
    ],
    [['-XepAllSuggestionsAsWarnings'], 499, { ...DEFAULTS, RequireExplicitNullMarking: 'WARNING' }],
  ])('gives what Error Prone 2.50.0 runs for %j', (flags, count, expected) => {
    const levels = checkLevels(flags);

    expect(levels?.size).toBe(count);
    expect(shown(levels)).toStrictEqual(
      Object.fromEntries(Object.entries(expected).filter(([, level]) => level !== undefined)),
    );
  });

  it('is undefined where Error Prone refuses the flags', () => {
    expect(checkLevels(['-Xep:UnicodeDirectionalityCharacters:OFF'])).toBeUndefined();
    expect(checkLevels(['-Xep:UnicodeDirectionalityCharacters:WARN'])).toBeUndefined();
    expect(checkLevels(['-Xep:NotACheck:OFF'])?.size).toBe(499);
  });
});

describe('runnerLevels', () => {
  const head = [
    '--errorprone-flag=-Xep:MissingSummary:WARN',
    '--errorprone-flag=-XepNitpickerFixChecks:/fix',
  ];

  it('runs the runner list, NullAway off without own classes, and lets later project levels win', () => {
    const levels = runnerLevels(head, { lombokUnsuppressed: true, immutableInReach: false });

    expect(levels?.has('AnnotationPosition')).toBe(true);
    expect(levels?.has('NullAway')).toBe(false);
    expect(levels?.has('ImmutableEnumChecker')).toBe(false);
    expect(levels?.get('MissingSummary')).toBe('WARNING');
    expect(lombokOff(head, true)).toStrictEqual([
      'MissingBraces',
      'MultiVariableDeclaration',
      'StatementSwitchToExpressionSwitch',
      'StringConcatToTextBlock',
      'UnnecessarilyFullyQualified',
      'UnrecognisedJavadocTag',
    ]);
  });
});

describe('narrowedRun level flags', () => {
  it('keeps the planned checks at their levels when a name turns off more than one check', () => {
    const wanted =
      runnerLevels([], { lombokUnsuppressed: false, immutableInReach: true }) ?? new Map();
    const { flags } = narrowedRun([], ['FloggerFormatString', 'ImmutableEnumChecker'], wanted);
    const levels = runnerLevels([], { lombokUnsuppressed: false, immutableInReach: true }, flags);

    expect([...(levels ?? new Map())]).toStrictEqual([
      ['FloggerFormatString', 'WARNING'],
      ['ImmutableEnumChecker', 'WARNING'],
      ['UnicodeDirectionalityCharacters', 'ERROR'],
    ]);
  });
});

describe('narrowedRun', () => {
  const head = ['--errorprone-flag=-Xep:MissingSummary:ERROR'];
  const plain = { lombokUnsuppressed: false, immutableInReach: true };
  const wanted = runnerLevels(head, plain) ?? new Map();

  it('keeps the planned checks when the level flags settle on them', () => {
    const run = narrowedRun(head, ['MissingSummary', 'SystemOut'], wanted);
    const levels = runnerLevels(head, plain, run.flags);

    expect(run.checks).toStrictEqual(['MissingSummary', 'SystemOut']);
    expect([...(levels ?? new Map())]).toStrictEqual([
      ['MissingSummary', 'ERROR'],
      ['SystemOut', 'WARNING'],
      ['UnicodeDirectionalityCharacters', 'ERROR'],
    ]);
  });

  it('also keeps the checks that share a name with a planned check, at the whole run levels', () => {
    const run = narrowedRun(head, ['CheckReturnValue'], wanted);
    const levels = runnerLevels(head, plain, run.flags);

    expect(run.checks).toStrictEqual(['CheckReturnValue', 'ReturnValueIgnored']);
    expect([...(levels ?? new Map())]).toStrictEqual([
      ['CheckReturnValue', wanted.get('CheckReturnValue')],
      ['ReturnValueIgnored', wanted.get('ReturnValueIgnored')],
      ['UnicodeDirectionalityCharacters', 'ERROR'],
    ]);
  });

  it('runs every check of the whole run, with Immutable off as the whole run has it, when nothing settles', () => {
    const levels = new Map([
      ['UnicodeDirectionalityCharacters', 'WARNING' as const],
      ['SystemOut', 'WARNING' as const],
    ]);

    expect(narrowedRun([], ['UnicodeDirectionalityCharacters'], levels)).toStrictEqual({
      checks: ['SystemOut', 'UnicodeDirectionalityCharacters'],
      flags: ['-Xep:Immutable:OFF'],
    });
    expect(
      narrowedRun(
        [],
        ['UnicodeDirectionalityCharacters'],
        new Map([...levels, ['Immutable', 'WARNING']]),
      ).flags,
    ).toStrictEqual([]);
  });

  it('grows a narrowed plan and leaves a plan with nothing to compile alone', () => {
    const plan = { kind: 'narrowed', files: ['A.java'], checks: ['ReturnValueIgnored'] } as const;

    expect(narrowedPlan(head, plan, wanted).plan).toStrictEqual({
      ...plan,
      checks: ['CheckReturnValue', 'ReturnValueIgnored'],
    });
    expect(narrowedPlan(head, { kind: 'none' }, wanted)).toStrictEqual({
      plan: { kind: 'none' },
      flags: [],
    });
  });
});

describe('checksNamed', () => {
  it('is empty for a name no check carries', () => {
    expect(checksNamed('NotACheckName')).toStrictEqual([]);
  });
});

describe('a global flag after a level it does not rewrite', () => {
  it('keeps that level', () => {
    const levels = checkLevels(['-Xep:FallThrough:OFF', '-XepAllErrorsAsWarnings']);

    expect(levels?.has('FallThrough')).toBe(false);
  });
});
