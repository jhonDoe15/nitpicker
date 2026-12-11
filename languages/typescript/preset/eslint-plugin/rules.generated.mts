import { partLoaders as part1 } from './registry/lazy/rules-1.generated.mts';
import { partLoaders as part2 } from './registry/lazy/rules-2.generated.mts';
import { partLoaders as part3 } from './registry/lazy/rules-3.generated.mts';
import { partLoaders as part4 } from './registry/lazy/rules-4.generated.mts';

type RuleLoaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

export const ruleLoaders: RuleLoaders = {
  ...part1,
  ...part2,
  ...part3,
  ...part4,
};
