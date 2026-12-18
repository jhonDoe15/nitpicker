import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ENGINE_FORMATJS_RULES, formatjsRulesOnEngine, formatjsSettings } from './i18n-engine.mts';
import { i18nRules } from './i18n-rules.mts';

const OFFSET = 'formatjs/no-offset';
const COMPLEX = 'formatjs/no-complex-selectors';
const DEFAULT_MESSAGE = 'formatjs/enforce-default-message';

/** The rules the engine lists in `formatjs/mod.rs`. */
function engineRules(): string[] {
  const source = readFileSync(
    new URL('../../../../../engine/src/typescript/rules/formatjs/mod.rs', import.meta.url),
    'utf8',
  );
  const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
  return [...listed.matchAll(/"([^"]+)"/gu)].map(([, ruleId]) => ruleId ?? '');
}

/** The rules entry the preset's i18n scope gives, with the settings it sets. */
function presetGroup(settings: unknown = { formatjs: {} }) {
  const rules = Object.fromEntries(
    Object.entries(i18nRules).map(([name, { setting }]) => [`formatjs/${name}`, setting]),
  );
  return { rules, settings };
}

describe('the formatjs rules on the engine', () => {
  it('lists the rules the engine has, which are the ones the preset turns on', () => {
    expect([...ENGINE_FORMATJS_RULES]).toEqual(engineRules());
  });

  it('runs every rule of the preset on the engine, with or without name lists', () => {
    const named = { formatjs: { additionalFunctionNames: ['t'], additionalComponentNames: ['T'] } };
    expect(formatjsRulesOnEngine([presetGroup(), presetGroup(named)])).toEqual(engineRules());
  });

  it('keeps a rule in JavaScript when a group gives options or settings the port does not read', () => {
    const options = { rules: { [OFFSET]: ['error', { a: 1 }] }, settings: { formatjs: {} } };
    expect(formatjsRulesOnEngine([options])).toEqual([]);
    expect(formatjsRulesOnEngine([presetGroup({ formatjs: { ignoreTag: true } })])).toEqual([]);
    expect(formatjsRulesOnEngine([presetGroup({})])).toEqual([]);
    const limit = { rules: { [COMPLEX]: ['error', { limit: 1.5 }] }, settings: { formatjs: {} } };
    expect(formatjsRulesOnEngine([limit])).toEqual([]);
    const scalar = { rules: { [COMPLEX]: ['error', 3] }, settings: { formatjs: {} } };
    expect(formatjsRulesOnEngine([scalar])).toEqual([]);
  });

  it('runs a rule a group turns off whatever the group sets', () => {
    expect(formatjsRulesOnEngine([{ rules: { [OFFSET]: 'off' }, settings: { a: 1 } }])).toEqual([
      OFFSET,
    ]);
  });

  it('reads the options the port knows', () => {
    const group = {
      rules: {
        [COMPLEX]: ['error', { limit: 3 }],
        'formatjs/enforce-placeholders': ['warn', { ignoreList: ['name'] }],
        [DEFAULT_MESSAGE]: ['error', 'anything'],
      },
      settings: { formatjs: {} },
    };
    expect(formatjsRulesOnEngine([group])).toEqual(Object.keys(group.rules));
  });

  it('sends the options of each chosen rule a group turns on, then its name lists', () => {
    const group = {
      rules: { [OFFSET]: 'error', [DEFAULT_MESSAGE]: ['error', 'literal'], [COMPLEX]: 'off' },
      settings: { formatjs: { additionalFunctionNames: ['t'] } },
    };
    expect(formatjsSettings(group, new Set([OFFSET, DEFAULT_MESSAGE, COMPLEX]))).toEqual([
      `${OFFSET}.options=[]`,
      `${DEFAULT_MESSAGE}.options=["literal"]`,
      'formatjs.additionalFunctionNames=["t"]',
    ]);
    expect(formatjsSettings(group, new Set([COMPLEX]))).toEqual([]);
  });
});
