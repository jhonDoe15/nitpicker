import { engineOnlyRule } from './engine-only-rule.mts';

export const rule = engineOnlyRule(
  'Report a list filtered, mapped or reversed to the end before a question that a few elements answer',
);
