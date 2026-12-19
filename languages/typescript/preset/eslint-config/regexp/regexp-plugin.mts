import type { ESLint, Rule } from 'eslint';
import { replayedByEngine } from '../../eslint-plugin/replay/engine-replay.mts';
import { ENGINE_REGEXP_RULES } from './regexp-engine.mts';
import { policyPlugin } from '../registry/policy-plugins.mts';

const regexp = policyPlugin('eslint-plugin-regexp');

function replayed(name: string, rule: Rule.RuleModule): Rule.RuleModule {
  const ruleId = `regexp/${name}`;
  return ENGINE_REGEXP_RULES.has(ruleId) ? replayedByEngine(ruleId, rule) : rule;
}

/** eslint-plugin-regexp with the rules the engine runs replayed from its findings on the files it read. */
export const regexpPlugin: ESLint.Plugin = {
  ...regexp,
  rules: Object.fromEntries(
    Object.entries(regexp.rules).map(([name, rule]) => [name, replayed(name, rule)]),
  ),
};
