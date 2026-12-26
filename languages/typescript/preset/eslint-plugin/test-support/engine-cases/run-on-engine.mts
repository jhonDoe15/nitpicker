import type { RuleTester } from 'eslint';
import { ENGINE_PLUGIN_RULES } from '../../engine/engine-rules.mts';
import { engineRule, type EngineRun } from './engine-rule.mts';

type TesterRun = Omit<EngineRun, 'name'> & {
  readonly tester: RuleTester;
  readonly title: string;
};

export function runOnEngine({ tester, title, ...run }: TesterRun): void {
  const name = /^[\w-]+/u.exec(title)?.[0] ?? '';
  if (!ENGINE_PLUGIN_RULES.has(name)) {
    throw new Error(`Start the title "${title}" with the name of the rule it tests.`);
  }
  tester.run(title, engineRule({ ...run, name }), run.tests);
}
