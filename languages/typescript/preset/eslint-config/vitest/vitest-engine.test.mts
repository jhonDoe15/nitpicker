import { readFileSync } from 'node:fs';
import vitest from '@vitest/eslint-plugin';
import { describe, expect, it } from 'vitest';
import { ENGINE_VITEST_RULES, vitestRulesOnEngine, vitestSettings } from './vitest-engine.mts';

const EXPECT_EXPECT = 'vitest/expect-expect';
const VALID_EXPECT = 'vitest/valid-expect';
const TITLES = 'vitest/no-identical-title';
const FOCUSED = 'vitest/no-focused-tests';

describe('the vitest rules on the engine', () => {
  it('knows the vitest rules the engine has, each one a rule of the plugin', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/vitest/mod.rs', import.meta.url),
      'utf8',
    );
    const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');

    expect([...ENGINE_VITEST_RULES]).toEqual(engineRules);
    const pluginRules = Object.keys(vitest.rules).map((name) => `vitest/${name}`);
    expect(engineRules.filter((ruleId) => !pluginRules.includes(ruleId))).toEqual([]);
  });

  it('runs a rule on the engine with the options the port reads', () => {
    const preset = {
      rules: {
        [EXPECT_EXPECT]: ['error', { assertFunctionNames: ['expect', 'assert', 'expectTypeOf'] }],
        [VALID_EXPECT]: ['error', { maxArgs: 2 }],
        [TITLES]: 'error',
        [FOCUSED]: ['error', { fixable: true }],
        'vitest/no-disabled-tests': 'warn',
      },
    };
    expect(vitestRulesOnEngine([preset])).toEqual([EXPECT_EXPECT, VALID_EXPECT, TITLES, FOCUSED]);
  });

  it('runs a rule on the engine whatever severity a group gives it', () => {
    const groups = [
      { rules: { [EXPECT_EXPECT]: ['warn', { additionalTestBlockFunctions: ['each'] }] } },
      { rules: { [VALID_EXPECT]: ['error'], [TITLES]: 1 } },
    ];
    expect(vitestRulesOnEngine(groups)).toEqual([EXPECT_EXPECT, VALID_EXPECT, TITLES]);
    expect(vitestSettings(groups[1] ?? { rules: {} }, new Set([VALID_EXPECT, TITLES]))).toEqual([
      'vitest/valid-expect.options=[]',
      'vitest/no-identical-title.options=[]',
    ]);
  });

  it('leaves a rule to the plugin when a group gives options the port does not read', () => {
    const odd = [
      { rules: { [EXPECT_EXPECT]: ['error', { assertFunctionNames: ['expect(foo)'] }] } },
      { rules: { [VALID_EXPECT]: ['error', { maxArgs: 1.5 }] } },
      { rules: { [VALID_EXPECT]: ['error', { minArgs: 1, unknown: true }] } },
      { rules: { [TITLES]: ['error', {}] } },
      { rules: { [TITLES]: ['error', { any: 1 }] } },
    ];
    for (const group of odd) {
      expect(vitestRulesOnEngine([group])).toEqual([]);
    }
    expect(
      vitestRulesOnEngine([{ rules: { [TITLES]: 'error' } }, odd[4] ?? { rules: {} }]),
    ).toEqual([]);
  });

  it('leaves the rules to the plugin in a group that sets the plugin settings', () => {
    const group = { rules: { [TITLES]: 'error' }, settings: { vitest: { typecheck: true } } };
    expect(vitestRulesOnEngine([group])).toEqual([]);
    expect(vitestRulesOnEngine([{ ...group, rules: { [TITLES]: 'off' } }])).toEqual([TITLES]);
  });

  it('sends the options of each rule a group turns on', () => {
    const group = {
      rules: {
        [VALID_EXPECT]: [2, { maxArgs: 2 }],
        [TITLES]: 'error',
        [EXPECT_EXPECT]: [0],
        'vitest/no-focused-tests': 'error',
      },
    };
    const chosen = new Set([VALID_EXPECT, TITLES, EXPECT_EXPECT]);
    expect(vitestSettings(group, chosen)).toEqual([
      'vitest/valid-expect.options=[{"maxArgs":2}]',
      'vitest/no-identical-title.options=[]',
    ]);
    expect(vitestSettings(group, new Set([TITLES]))).toEqual([
      'vitest/no-identical-title.options=[]',
    ]);
  });
});
