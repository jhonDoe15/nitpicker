import type { Linter, Rule, RuleTester } from 'eslint';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import type { Fields } from '../../../../../../shared/values/readers.mts';
import { ENGINE_PLUGIN_RULES } from '../../engine/engine-rules.mts';
import type { RuleTests } from './answers/engine-case.mts';
import { engineRule } from './engine-rule.mts';
import { offersOnEngine, testsWithoutOffers } from './offers.mts';

type TesterRun = {
  readonly tester: RuleTester;
  readonly title: string;
  readonly rule: Rule.RuleModule;
  readonly config: Linter.Config;
  readonly tests: RuleTests;
  readonly policy: Fields;
};

export function runOnEngine({ tester, title, rule, config, tests, policy }: TesterRun): void {
  const name = /^[\w-]+/u.exec(title)?.[0] ?? '';
  if (!ENGINE_PLUGIN_RULES.has(name)) {
    throw new Error(`Start the title "${title}" with the name of the rule it tests.`);
  }
  if (findEngine(process.env) !== undefined) {
    const run = { name, rule, config, tests, policy };
    const checked = offersOnEngine(name) ? tests : testsWithoutOffers(tests);
    tester.run(`${title} (engine)`, engineRule(run), checked);
  }
}
