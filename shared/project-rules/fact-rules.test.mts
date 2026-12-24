import { describe, expect, it } from 'vitest';
import { DESIGN_RULE_IDS, designRules } from './design/design-rules.mts';
import { enforcementOf, factRuleSettings } from './fact-rules.mts';
import type { LanguageColumns } from './typed/rule-types.mts';

const LAYOUT = ['layout.sharedRoots', 'layout.featureRoots'];

describe('factRuleSettings', () => {
  it.each([
    ['java', [...LAYOUT, 'testConsole', 'protocols']],
    ['kotlin', [...LAYOUT, 'testConsole', 'protocols']],
  ])(
    'gives %s the feature layout keys that contract-infrastructure-type reads',
    (language, keys) => {
      expect(factRuleSettings(language)).toEqual(keys);
    },
  );

  it('lists each setting once when a fact rule and contract-infrastructure-type read it', () => {
    const settings = factRuleSettings('python');

    expect(LAYOUT.map((key) => settings.filter((setting) => setting === key).length)).toEqual([
      1, 1,
    ]);
  });
});

describe('designRules', () => {
  it('lists every design rule, reporting only those that do not fail the run', () => {
    const rules = designRules(DESIGN_RULE_IDS);

    expect(rules.map(({ id }) => id)).toEqual(Object.values(DESIGN_RULE_IDS));
    expect(rules.filter(({ reportOnly }) => reportOnly !== true).map(({ id }) => id)).toEqual([
      'mutable-state-escape',
      'protocol-contract',
      'unread-result-field',
      'needless-parameter',
    ]);
  });
});

describe('enforcementOf', () => {
  const columns: LanguageColumns = { java: 'partial', python: true };

  it.each([
    ['java', 'partial'],
    ['python', true],
    ['kotlin', undefined],
    ['cobol', undefined],
  ])('reads the %s column as %s', (language, expected) => {
    expect(enforcementOf(columns, language)).toBe(expected);
  });

  it('reads nothing without columns', () => {
    expect(enforcementOf(undefined, 'java')).toBeUndefined();
  });
});
