import { engineOnlyRule } from './engine-only-rule.mts';

export const rule = engineOnlyRule(
  'Report every key of an object, map or set listed on each pass to test for one',
);
