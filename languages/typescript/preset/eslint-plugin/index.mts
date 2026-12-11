import type { ESLint, Rule } from 'eslint';
import { NITPICKER_RULE_NAMES, nitpickerRulesNamed } from './plugin-rules.mts';

export type NitpickerPlugin = ESLint.Plugin & {
  readonly rules: Readonly<Record<string, Rule.RuleModule>>;
};

export const nitpickerRules: NitpickerPlugin = {
  meta: {
    name: 'nitpicker',
    version: '0.1.0',
  },
  rules: await nitpickerRulesNamed(NITPICKER_RULE_NAMES),
};
