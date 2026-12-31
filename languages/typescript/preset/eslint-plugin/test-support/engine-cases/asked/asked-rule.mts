import type { Rule } from 'eslint';
import type { Fields } from '../../../../../../../shared/values/readers.mts';
import { nitpickerRules } from '../../../index.mts';
import { engineRule } from '../engine-rule.mts';

/** One of our rules for a test with a linter of its own: it asks the engine about each file it is given. */
export function askedRule(name: string, policy: Fields = {}, project?: string): Rule.RuleModule {
  return {
    meta: nitpickerRules.rules[name]?.meta ?? {},
    create(context) {
      const { cwd, filename, sourceCode, languageOptions } = context;
      const options = Array.from<unknown>(context.options);
      const tested = { code: sourceCode.text, filename, options };
      const tests = { valid: [tested], invalid: [] };
      const config = { languageOptions };
      const run = { name, config, tests, policy, offers: true, cwd: project ?? cwd };
      return engineRule(run).create(context);
    },
  };
}

/** The message templates of one of our rules, by message id. */
export function ruleMessages(name: string): Readonly<Record<string, string>> {
  return nitpickerRules.rules[name]?.meta?.messages ?? {};
}
