import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { translatePlan } from '../../oxlint-translation.mts';
import type { OxlintPlan, Translation } from '../../plan/oxlint-shapes.mts';
import { type NodeReplay, withNodeReplay, writtenReplay } from './node-replay.mts';
import { replayHook } from './replay-pass.mts';
import type { ReplayHolds } from '../../../../preset/eslint-plugin/replay/decorations/replay-decoration.mts';

const PLAIN = 'nitpicker/no-silent-catch';
const TYPED = 'nitpicker/no-mutating-method-in-domain';
const OTHER = 'react-x/no-leaked-render';
const REGEXP = 'regexp/no-empty-group';
const CORE = 'no-restricted-syntax';
const VITEST = 'vitest/valid-expect';
const JEST = 'jest/valid-expect';
const NODE_TEST = 'node-test/valid-title';
const MOCHA = 'mocha/valid-title';
const CYPRESS = 'cypress/no-pause';
const PLAYWRIGHT = 'playwright/no-page-pause';
const FORMATJS = 'formatjs/no-offset';
const HOLDS_NONE: ReplayHolds = 'no-conditions';
const HOLDS_19: ReplayHolds = 'react-19';
const HOLDS_BEFORE_19: ReplayHolds = 'react-before-19';

function replayOf(overrides: Partial<NodeReplay> = {}): NodeReplay {
  return {
    rows: new Map(),
    plainFiles: new Set(['a.ts', 'b.ts']),
    typedFiles: new Set(['a.ts']),
    plainRules: new Set([PLAIN, OTHER]),
    typedRules: new Set([TYPED]),
    handedBack: new Set(),
    conditionsHold: () => true,
    ...overrides,
  };
}

function planOf(
  rules: Readonly<Record<string, unknown>>,
  typedPluginRules: string[] = [],
): OxlintPlan {
  return {
    groups: [{ files: ['a.ts', 'b.ts', 'c.ts'], rules }],
    noInlineConfig: [],
    typedPluginRules,
    ruleMessages: {},
    nativeRules: [],
  };
}

function stagedRules({ partitions }: Pick<Translation, 'partitions'>): unknown[][] {
  return partitions.map(({ overrides }) => overrides.map(({ rules }) => rules));
}

describe('rules Node replays', () => {
  it('are the own engine rules, on the files the engine answered for them', () => {
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error', [OTHER]: 'error' }), replayOf());

    expect(groups).toEqual([
      {
        files: ['a.ts', 'b.ts'],
        rules: { [PLAIN]: 'error', [OTHER]: 'error' },
        replayRules: [PLAIN],
      },
      { files: ['c.ts'], rules: { [PLAIN]: 'error', [OTHER]: 'error' } },
    ]);
  });

  it('need typed answers for a typed rule', () => {
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error', [TYPED]: 'error' }), replayOf());

    expect(groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
      [['a.ts'], [PLAIN, TYPED]],
      [['b.ts'], [PLAIN]],
      [['c.ts'], undefined],
    ]);
  });

  it('leave a rule the engine handed back on a file to the plugin host there', () => {
    const replay = replayOf({ handedBack: new Set([JSON.stringify(['b.ts', PLAIN])]) });
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error' }), replay);

    expect(groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
      [['a.ts'], [PLAIN]],
      [['b.ts', 'c.ts'], undefined],
    ]);
  });

  it('are still replayed on a file where the engine handed back another rule', () => {
    const replay = replayOf({
      plainRules: new Set([PLAIN, REGEXP]),
      handedBack: new Set([JSON.stringify(['b.ts', REGEXP])]),
    });
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error', [REGEXP]: 'error' }), replay);

    expect(groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
      [['a.ts'], [PLAIN, REGEXP]],
      [['b.ts'], [PLAIN]],
      [['c.ts'], undefined],
    ]);
  });

  it('keep hand-back rows out of the replayed findings', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-node-replay-'));
    try {
      const file = path.join(folder, 'replay.jsonl');
      const found = { file: 'a.ts', line: 1, column: 1 };
      const replay = writtenReplay(
        file,
        {
          findings: [
            { ...found, rule: '_HandBack', message: `${PLAIN},regexp/no-empty-group` },
            { ...found, rule: PLAIN, message: 'kept' },
          ],
          sections: {
            file: ['a.ts'],
            ownFile: ['a.ts'],
            rule: [PLAIN],
            typedFile: [],
            typedRule: [],
          },
        },
        () => true,
      );

      expect([...replay.handedBack]).toEqual([
        JSON.stringify(['a.ts', PLAIN]),
        JSON.stringify(['a.ts', 'regexp/no-empty-group']),
      ]);
      expect(replay.rows.get('a.ts')?.map(({ message }) => message)).toEqual(['kept']);
      expect(readFileSync(file, 'utf8')).not.toContain('_HandBack');
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('take the rows of unwrapped rules, and of wrapped rules only where the group records how they are worded', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-node-replay-'));
    try {
      const found = { file: 'a.ts', line: 1, column: 1 };
      const rules = [REGEXP, CORE, VITEST, JEST, NODE_TEST, MOCHA, FORMATJS, OTHER, PLAIN];
      const replay = writtenReplay(
        path.join(folder, 'replay.jsonl'),
        {
          findings: [
            ...rules.map((rule) => ({ ...found, rule, message: rule })),
            { ...found, rule: '!parse', message: 'b.ts' },
            { ...found, rule: 'nitpicker/not-asked', message: 'not asked' },
          ],
          sections: {
            file: ['a.ts'],
            ownFile: ['a.ts'],
            rule: rules,
            typedFile: [],
            typedRule: [],
          },
        },
        () => true,
      );
      const { groups } = withNodeReplay(
        planOf(Object.fromEntries(rules.map((rule) => [rule, 'error']))),
        replay,
      );

      expect(replay.rows.get('a.ts')?.map(({ message }) => message)).toEqual([
        REGEXP,
        CORE,
        VITEST,
        JEST,
        NODE_TEST,
        MOCHA,
        FORMATJS,
        OTHER,
        PLAIN,
      ]);
      expect(groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
        [['a.ts'], [REGEXP, CORE, VITEST, JEST, NODE_TEST, MOCHA, FORMATJS, PLAIN]],
        [['b.ts', 'c.ts'], undefined],
      ]);
      const decorated = planOf(Object.fromEntries(rules.map((rule) => [rule, 'error'])));
      const withDecoration = {
        ...decorated,
        groups: decorated.groups.map((group) => ({
          ...group,
          replayDecorations: { [OTHER]: { suffixes: [' Hint.'], holds: 'no-conditions' as const } },
        })),
      };

      expect(withNodeReplay(withDecoration, replay).groups[0]?.replayRules).toContain(OTHER);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('replay a third-party row only without conditions, as the plugin host does', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-node-replay-'));
    try {
      const sections = {
        file: ['a.ts'],
        ownFile: ['a.ts'],
        rule: [REGEXP, PLAIN],
        typedFile: [],
        typedRule: [],
      };
      const asked: string[] = [];
      const { conditionsHold } = writtenReplay(
        path.join(folder, 'replay.jsonl'),
        { findings: [], sections },
        (ruleId) => {
          asked.push(ruleId);
          return true;
        },
      );
      const conditions = [['kind', 'value'] as const];

      expect(conditionsHold(REGEXP, conditions, 'a.ts')).toBe(false);
      expect(conditionsHold(REGEXP, [], 'a.ts')).toBe(true);
      expect(conditionsHold(PLAIN, conditions, 'a.ts')).toBe(true);
      expect(asked).toEqual([PLAIN]);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('leave rules that still need a program to ESLint', () => {
    const plan = planOf({ [TYPED]: 'error' }, [TYPED]);

    expect(withNodeReplay(plan, replayOf()).groups).toEqual(plan.groups);
  });

  it('skip an own rule the engine gave no answers for', () => {
    const plan = planOf({ 'nitpicker/not-answered': 'error' });

    expect(withNodeReplay(plan, replayOf()).groups).toEqual(plan.groups);
  });

  it('leave the plan alone when the engine did not run', () => {
    const plan = planOf({ [PLAIN]: 'error' });

    expect(withNodeReplay(plan, undefined)).toBe(plan);
  });

  it('are not staged for oxlint, but keep their names for directive comments', () => {
    const plan = withNodeReplay(planOf({ [PLAIN]: 'error' }), replayOf());
    const translation = translatePlan(plan, { nativeRules: new Map(), bridgedRules: new Set() });

    expect(stagedRules(translation)).toEqual([[{}], [{ 'js-nitpicker/no-silent-catch': 'error' }]]);
    expect(translation.ruleNames.get('js-nitpicker/no-silent-catch')).toBe(PLAIN);
    expect([...translation.replayed]).toEqual([
      ['a.ts', [PLAIN]],
      ['b.ts', [PLAIN]],
    ]);
  });

  it('take the Cypress and Playwright rules the engine ran, so their plugins are not staged', () => {
    const replay = replayOf({ plainRules: new Set([CYPRESS, PLAYWRIGHT]) });
    const rules = { [CYPRESS]: 'error', [PLAYWRIGHT]: 'error' };
    const plan = withNodeReplay(planOf(rules), replay);
    const translation = translatePlan(plan, { nativeRules: new Map(), bridgedRules: new Set() });

    expect(plan.groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
      [
        ['a.ts', 'b.ts'],
        [CYPRESS, PLAYWRIGHT],
      ],
      [['c.ts'], undefined],
    ]);
    expect(stagedRules(translation)).toEqual([
      [{}],
      [{ 'js-cypress/no-pause': 'error', 'js-playwright/no-page-pause': 'error' }],
    ]);
  });
});

describe('the replay hook', () => {
  const naming = { messageIdOf: () => undefined };
  const directiveFiles: { file: string }[] = [];
  const row = { file: 'a.ts', rule: PLAIN, line: 1, column: 1, message: 'found' };

  it('is absent without a replay or without replayed files', () => {
    const translation = {
      replayed: new Map([['a.ts', [PLAIN]]]),
      ruleNames: new Map<string, string>(),
    };
    const none = { replayed: new Map<string, string[]>(), ruleNames: new Map<string, string>() };

    expect(replayHook({ stage: '.', translation, naming, replay: undefined, directiveFiles })).toBe(
      undefined,
    );
    expect(
      replayHook({ stage: '.', translation: none, naming, replay: replayOf(), directiveFiles }),
    ).toBe(undefined);
  });

  it('words and keeps rows as the wrapped module would report them', () => {
    const stage = mkdtempSync(path.join(tmpdir(), 'nitpicker-replay-hook-'));
    try {
      writeFileSync(path.join(stage, 'a.ts'), 'foo();\nbar();\nbaz();\n');
      const react = [['react-major-at-least', '19']] as const;
      const rows = [
        { ...row, rule: OTHER, message: 'Found it' },
        { ...row, rule: OTHER, line: 2, message: 'Only on 19', conditions: react },
        { ...row, rule: REGEXP, line: 3, message: 'kept', conditions: react },
      ];
      const translation = {
        replayed: new Map([['a.ts', [OTHER, REGEXP]]]),
        ruleNames: new Map<string, string>(),
        replayDecorations: new Map([
          ['a.ts', { [OTHER]: { suffixes: [' Fix it.', ' Later.'], holds: HOLDS_NONE } }],
        ]),
      };
      const before19 = {
        ...translation,
        replayDecorations: new Map([
          ['a.ts', { [OTHER]: { suffixes: [], holds: HOLDS_BEFORE_19 } }],
        ]),
      };
      const from19 = {
        ...translation,
        replayDecorations: new Map([['a.ts', { [OTHER]: { suffixes: [], holds: HOLDS_19 } }]]),
      };
      const conditionsHold = (_rule: string, conditions: unknown): boolean =>
        conditions === undefined;
      const replay = replayOf({ rows: new Map([['a.ts', rows]]), conditionsHold });
      const messages = (given: Parameters<typeof replayHook>[0]['translation']) =>
        replayHook({ stage, translation: given, naming, replay, directiveFiles })?.([
          { typeAware: false, files: ['a.ts'], results: [] },
        ])[0]?.results[0]?.messages.map(({ message }) => message);

      expect(messages(translation)).toEqual(['Found it. Fix it. Later.']);
      expect(messages(before19)).toEqual(['Found it']);
      expect(messages(from19)).toEqual(['Found it', 'Only on 19']);
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  });

  it('adds rows for staged files only and leaves the other results alone', () => {
    const stage = mkdtempSync(path.join(tmpdir(), 'nitpicker-replay-hook-'));
    try {
      writeFileSync(path.join(stage, 'a.ts'), 'foo();\n');
      const replayed = new Map([
        ['a.ts', [PLAIN]],
        ['../outside.ts', [PLAIN]],
        ['b.ts', [PLAIN]],
      ]);
      const translation = { replayed, ruleNames: new Map<string, string>() };
      const replay = replayOf({ rows: new Map([['a.ts', [row]]]) });
      const hook = replayHook({ stage, translation, naming, replay, directiveFiles });
      const other = { filePath: 'c.ts', messages: [] };

      const results = (
        hook?.([
          {
            typeAware: false,
            files: ['a.ts', '../outside.ts', 'b.ts', 'c.ts'],
            results: [other],
          },
        ]) ?? []
      ).flatMap((pass) => pass.results);

      expect(results.map(({ filePath }) => filePath)).toEqual(['c.ts', 'a.ts']);
      expect(results[1]?.messages.map(({ ruleId, message }) => [ruleId, message])).toEqual([
        [PLAIN, 'found'],
      ]);
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  });
});
