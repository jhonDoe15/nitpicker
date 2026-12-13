import type { Rule } from 'eslint';
import hooks from 'eslint-plugin-react-hooks';
import { isReactXRuleOnEngine } from '../../../eslint-plugin/engine/engine-requests.mts';
import { replayedByEngine } from '../../../eslint-plugin/replay/engine-replay.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { ruleNamed } from '../../typed/rule-views.mts';

const SETTINGS_KEY = 'react-hooks';

function withDefaults(context: Rule.RuleContext): boolean {
  const effectHooks = fieldOf(fieldOf(context.settings, SETTINGS_KEY), 'additionalEffectHooks');
  return context.options.length === 0 && typeof effectHooks !== 'string';
}

/** A `react-hooks` rule, answered by the engine where it runs and the rule has no options or effect hook settings,
 * which the engine does not read. */
export function hooksRule(name: string): Rule.RuleModule {
  const ruleId = `${SETTINGS_KEY}/${name}`;
  const upstream = ruleNamed(hooks.rules, name);
  if (!isReactXRuleOnEngine(ruleId)) {
    return upstream;
  }
  const replayed = replayedByEngine(ruleId, upstream);
  return {
    ...upstream,
    create: (context) => (withDefaults(context) ? replayed : upstream).create(context),
  };
}
