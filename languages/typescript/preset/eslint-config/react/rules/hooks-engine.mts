import type { Rule } from 'eslint';
import { isReactXRuleOnEngine } from './react-x/react-x-engine.mts';
import { replayedByEngine } from '../../../eslint-plugin/replay/engine-replay.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { ruleNamed } from '../../typed/rule-views.mts';
import {
  PLAIN_REPLAY,
  type ReplayGiven,
  withReplayDecoration,
} from '../../../eslint-plugin/replay/decorations/replay-decoration.mts';
import { policyPlugin } from '../../registry/policy-plugins.mts';

const hooks = policyPlugin('eslint-plugin-react-hooks');

const SETTINGS_KEY = 'react-hooks';

function withDefaults({ options, settings }: ReplayGiven): boolean {
  const effectHooks = fieldOf(fieldOf(settings, SETTINGS_KEY), 'additionalEffectHooks');
  return options.length === 0 && typeof effectHooks !== 'string';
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
  return withReplayDecoration(
    {
      ...upstream,
      create: (context) => (withDefaults(context) ? replayed : upstream).create(context),
    },
    (given) => (withDefaults(given) ? PLAIN_REPLAY : undefined),
  );
}
