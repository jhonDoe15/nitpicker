import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { regexpRuleIds } from './regexp-rules.mts';
import { ENGINE_REGEXP_RULES, isRegexpRuleOnEngine, regexpSettings } from './regexp-engine.mts';

const ALL = new Set(ENGINE_REGEXP_RULES);

describe('the regexp rules on the engine', () => {
  it('knows the regexp rules the engine has, all of them in the policy', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/regexp/mod.rs', import.meta.url),
      'utf8',
    );
    const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');

    expect([...ENGINE_REGEXP_RULES]).toEqual(engineRules);
    expect(engineRules.filter((ruleId) => !regexpRuleIds.includes(ruleId))).toEqual([]);
  });

  it('leaves a rule given options to the plugin', () => {
    expect(isRegexpRuleOnEngine(['regexp/no-obscure-range', 'error'])).toBe(true);
    expect(isRegexpRuleOnEngine(['regexp/no-obscure-range', ['error']])).toBe(true);
    expect(isRegexpRuleOnEngine(['regexp/no-obscure-range', ['error', { allowed: 'all' }]])).toBe(
      false,
    );
    expect(isRegexpRuleOnEngine(['regexp/no-useless-flag', 'error'])).toBe(false);
    expect(
      isRegexpRuleOnEngine(['regexp/no-useless-flag', ['error', { ignore: ['s', 'i', 'm'] }]]),
    ).toBe(true);
    expect(
      isRegexpRuleOnEngine(['regexp/no-useless-flag', ['error', { ignore: ['i', 'm'] }]]),
    ).toBe(false);
    expect(
      isRegexpRuleOnEngine([
        'regexp/no-useless-flag',
        ['error', { ignore: ['i', 'm', 's'], strictTypes: false }],
      ]),
    ).toBe(false);
    expect(isRegexpRuleOnEngine(['regexp/no-useless-flag', ['error', 'i']])).toBe(false);
    expect(isRegexpRuleOnEngine(['regexp/no-lazy-ends', ['error', { ignorePartial: false }]])).toBe(
      false,
    );
  });

  it('tells the engine which global objects ESLint declares', () => {
    const rules = { 'regexp/no-useless-range': 'error' };

    expect(regexpSettings({ rules }, ALL)).toEqual(['regexp/globals=RegExp,globalThis']);
    expect(regexpSettings({ rules, globals: { window: 'readonly', self: 'off' } }, ALL)).toEqual([
      'regexp/globals=RegExp,globalThis,window',
    ]);
    expect(regexpSettings({ rules, globals: { RegExp: 'off', global: 'writable' } }, ALL)).toEqual([
      'regexp/globals=globalThis,global',
    ]);
    expect(regexpSettings({ rules, globals: { String: 'off', NaN: 'off' } }, ALL)).toEqual([
      'regexp/globals=RegExp,globalThis',
      'regexp/globals-off=String,NaN',
    ]);
    expect(regexpSettings({ rules }, new Set())).toEqual([]);
  });

  it('reads the allowed character ranges as the plugin does', () => {
    const rules = { 'regexp/no-obscure-range': 'error' };
    const ranges = (allowed: unknown) =>
      regexpSettings({ rules, settings: { regexp: { allowedCharacterRanges: allowed } } }, ALL)[1];

    expect(ranges(undefined)).toBeUndefined();
    expect(ranges('')).toBeUndefined();
    expect(ranges('all')).toBe('regexp/allowed-ranges=all');
    expect(ranges(['alphanumeric', 'а-я'])).toBe(
      'regexp/allowed-ranges=48-57;65-90;97-122;1072-1103',
    );
    expect(ranges(['😀-😂', 'all'])).toBe('regexp/allowed-ranges=all');
    expect(ranges(['a-', 'all'])).toBe('regexp/allowed-ranges=invalid');
    expect(ranges([5])).toBe('regexp/allowed-ranges=invalid');
    expect(ranges({ all: true })).toBe('regexp/allowed-ranges=invalid');
    expect(ranges([])).toBe('regexp/allowed-ranges=');
  });
});
