import { describe, expect, it } from 'vitest';
import { fieldOf, listOf, textOf, textsOf } from '../../../shared/values/readers.mts';
import { strictBoundaryRules } from './architecture/strict-boundary-rules.mts';
import { reactRuleIds as untypedReactRuleIds } from './eslint-config/react/react-rules.mts';
import { strictPresetConfig } from './eslint-config/strict.mts';
import { defaultResolvedLayout } from './layout.mts';
import { strictEslintRuleIds } from './eslint-config/policy/strict-rule-ids.mts';
import { isTypescriptStrictRule } from './strict-rules.mts';

const reactRuleIds = textsOf(untypedReactRuleIds);
const PARAMETER_ONLY_RULE = '@typescript-eslint/no-unused-vars';

describe('strict rule ids', () => {
  it('list exactly the rules of the real strict preset config', () => {
    const fromConfig = strictPresetConfig(defaultResolvedLayout, {})
      .flatMap((entry) => Object.keys(entry.rules ?? {}))
      .filter((rule) => rule !== PARAMETER_ONLY_RULE);
    expect(
      new Set(strictEslintRuleIds),
      'a strict rule was added or removed: update strictEslintRuleIds in languages/typescript/preset/eslint-config/policy/strict-rule-ids.mts',
    ).toEqual(new Set(fromConfig));
  });

  it('recognises every ESLint and boundary rule of the preset', () => {
    const rules = [
      ...strictEslintRuleIds,
      ...listOf(strictBoundaryRules()).map((rule) => textOf(fieldOf(rule, 'name'))),
    ];
    expect(rules.filter((rule) => rule === 'curly')).toEqual(['curly']);
    expect(rules.filter((rule) => !isTypescriptStrictRule(rule))).toEqual([]);
  });

  it('recognises every React rule as strict without listing it among the always-on rules', () => {
    expect(reactRuleIds.filter((id) => id === 'nitpicker/react-no-effect-derived-state')).toEqual([
      'nitpicker/react-no-effect-derived-state',
    ]);
    expect(reactRuleIds.filter((rule) => !isTypescriptStrictRule(rule))).toEqual([]);
    expect(reactRuleIds.filter((rule) => strictEslintRuleIds.includes(rule))).toEqual([]);
  });
});
