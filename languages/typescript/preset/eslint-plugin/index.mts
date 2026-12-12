import type { ESLint, Rule } from 'eslint';
import { directoryRules } from './eager-rules.generated.mts';
import { pluginRule } from './plugin-rules.mts';

export type NitpickerPlugin = ESLint.Plugin & {
  readonly rules: Readonly<Record<string, Rule.RuleModule>>;
};

export const nitpickerRules: NitpickerPlugin = {
  meta: {
    name: 'nitpicker',
    version: '0.1.0',
  },
  rules: Object.fromEntries(
    Object.entries(directoryRules).map(([name, rule]) => pluginRule(name, rule)),
  ),
};
