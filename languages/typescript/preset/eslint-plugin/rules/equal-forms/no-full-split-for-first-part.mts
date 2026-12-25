import { engineOnlyRule } from './engine-only-rule.mts';

export const rule = engineOnlyRule(
  'Report a text split at every line break to read only the first part',
);
