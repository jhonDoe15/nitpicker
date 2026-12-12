import type { ESLint, Rule } from 'eslint';
import vitest from '@vitest/eslint-plugin';
import { replayedByEngine } from '../../eslint-plugin/replay/engine-replay.mts';
import { ENGINE_VITEST_RULES } from './vitest-engine.mts';

function replayed(name: string, rule: Rule.RuleModule): Rule.RuleModule {
  const ruleId = `vitest/${name}`;
  return ENGINE_VITEST_RULES.has(ruleId) ? replayedByEngine(ruleId, rule) : rule;
}

const rules = vitest.rules as unknown as Record<string, Rule.RuleModule>;

/** @vitest/eslint-plugin with the rules the engine runs replayed from its findings on the files it read. */
export const vitestPlugin: ESLint.Plugin = {
  ...(vitest as unknown as ESLint.Plugin),
  rules: Object.fromEntries(
    Object.entries(rules).map(([name, rule]) => [name, replayed(name, rule)]),
  ),
};
