import { partRules as part1 } from './registry/eager-1.generated.mts';
import { partRules as part2 } from './registry/eager-2.generated.mts';
import { partRules as part3 } from './registry/eager-3.generated.mts';
import { partRules as part4 } from './registry/eager-4.generated.mts';

export const directoryRules = {
  ...part1,
  ...part2,
  ...part3,
  ...part4,
};
