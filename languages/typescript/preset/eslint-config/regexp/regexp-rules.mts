import {
  patternRuleHints,
  patternRuleIds,
} from '../../../../../shared/rules/regex/pattern-rules.mts';

const USELESS_FLAG_HINT =
  ' Remove the flag: a `g` or `y` regex keeps `lastIndex` between calls, so a reused one gives order-dependent results.';

const MISSING_G_FLAG_HINT = ' Add the `g` flag: without it the call throws a TypeError.';

const JAVASCRIPT_HINTS = new Map([
  ['regexp/no-useless-flag', USELESS_FLAG_HINT],
  ['regexp/no-missing-g-flag', MISSING_G_FLAG_HINT],
]);

const SELF_EXPLAINING_RULES = [
  'regexp/no-escape-backspace',
  'regexp/no-useless-dollar-replacements',
];

export function regexpRuleHints(): [string, string][] {
  return [...patternRuleHints(), ...JAVASCRIPT_HINTS];
}

export const regexpRuleIds = [
  ...patternRuleIds,
  ...JAVASCRIPT_HINTS.keys(),
  ...SELF_EXPLAINING_RULES,
].toSorted();
