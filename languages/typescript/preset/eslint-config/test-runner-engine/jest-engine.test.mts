import { readFileSync } from 'node:fs';
import jest from 'eslint-plugin-jest';
import { describe, expect, it } from 'vitest';
import { ENGINE_JEST_RULES, jestRulesOnEngine, jestSettings } from './jest-engine.mts';

const EXPECT_EXPECT = 'jest/expect-expect';
const VALID_EXPECT = 'jest/valid-expect';
const TITLES = 'jest/no-identical-title';

describe('the jest rules on the engine', () => {
  it('knows the jest rules the engine has, each one a rule of the plugin', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/vitest/mod.rs', import.meta.url),
      'utf8',
    );
    const listed = /pub const JEST_RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');

    expect([...ENGINE_JEST_RULES]).toEqual(engineRules);
    const pluginRules = Object.keys(jest.rules).map((name) => `jest/${name}`);
    expect(engineRules.filter((ruleId) => !pluginRules.includes(ruleId))).toEqual([]);
  });

  it('runs a rule on the engine with the options the port reads', () => {
    const preset = {
      rules: {
        [EXPECT_EXPECT]: ['error', { assertFunctionNames: ['expect', 'assert', 'expectTypeOf'] }],
        [VALID_EXPECT]: ['error', { maxArgs: 2 }],
        [TITLES]: 'error',
        'jest/no-interpolation-in-snapshots': 'error',
      },
    };
    expect(jestRulesOnEngine([preset])).toEqual([EXPECT_EXPECT, VALID_EXPECT, TITLES]);
  });

  it('reads the options of the jest schemas, which allow no minimum of arguments below zero', () => {
    const groups = [
      { rules: { [VALID_EXPECT]: ['error', { minArgs: 0, alwaysAwait: true }] } },
      { rules: { 'jest/no-conditional-in-test': ['error', { allowOptionalChaining: false }] } },
    ];
    expect(jestRulesOnEngine(groups)).toEqual([VALID_EXPECT, 'jest/no-conditional-in-test']);
    expect(jestRulesOnEngine([{ rules: { [VALID_EXPECT]: ['error', { minArgs: -1 }] } }])).toEqual(
      [],
    );
    expect(
      jestRulesOnEngine([{ rules: { 'jest/no-conditional-expect': ['error', { a: 1 }] } }]),
    ).toEqual([]);
  });

  it('runs a rule on the engine whatever severity a group gives it', () => {
    const groups = [
      { rules: { [EXPECT_EXPECT]: ['warn', { additionalTestBlockFunctions: ['each'] }] } },
      { rules: { [VALID_EXPECT]: ['error'], [TITLES]: 1 } },
    ];
    expect(jestRulesOnEngine(groups)).toEqual([EXPECT_EXPECT, VALID_EXPECT, TITLES]);
    expect(jestSettings(groups[1] ?? { rules: {} }, new Set([VALID_EXPECT, TITLES]))).toEqual([
      'jest/valid-expect.options=[]',
      'jest/no-identical-title.options=[]',
    ]);
  });

  it.each([
    ['a call as assert name', { [EXPECT_EXPECT]: ['error', { assertFunctionNames: ['f(x)'] }] }],
    ['a count that is not whole', { [VALID_EXPECT]: ['error', { maxArgs: 1.5 }] }],
    ['an unknown option', { [VALID_EXPECT]: ['error', { minArgs: 1, unknown: true }] }],
    ['options to a rule without options', { [TITLES]: ['error', {}] }],
  ])('leaves a rule to the plugin for %s', (_name, rules) => {
    expect(jestRulesOnEngine([{ rules }])).toEqual([]);
  });

  it('leaves a rule to the plugin when one group gives it options the port does not read', () => {
    const odd = { rules: { [TITLES]: ['error', { any: 1 }] } };
    expect(jestRulesOnEngine([odd])).toEqual([]);
    expect(jestRulesOnEngine([{ rules: { [TITLES]: 'error' } }, odd])).toEqual([]);
  });

  it('leaves the rules to the plugin in a group that sets the plugin settings', () => {
    const group = {
      rules: { [TITLES]: 'error' },
      settings: { jest: { globalPackage: 'node:test' } },
    };
    expect(jestRulesOnEngine([group])).toEqual([]);
    expect(jestRulesOnEngine([{ ...group, rules: { [TITLES]: 'off' } }])).toEqual([TITLES]);
  });

  it('sends the options of each rule a group turns on', () => {
    const group = {
      rules: {
        [VALID_EXPECT]: [2, { maxArgs: 2 }],
        [TITLES]: 'error',
        [EXPECT_EXPECT]: [0],
        'jest/no-focused-tests': 'error',
      },
    };
    const chosen = new Set([VALID_EXPECT, TITLES, EXPECT_EXPECT]);
    expect(jestSettings(group, chosen)).toEqual([
      'jest/valid-expect.options=[{"maxArgs":2}]',
      'jest/no-identical-title.options=[]',
    ]);
    expect(jestSettings(group, new Set([TITLES]))).toEqual(['jest/no-identical-title.options=[]']);
  });
});
