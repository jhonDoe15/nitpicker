import { textsOf } from '../../../../../../shared/values/readers.mts';
import { regexpRuleIds as untypedRegexpRuleIds } from '../../regexp/regexp-rules.mts';

export const regexpRuleIds: string[] = textsOf(untypedRegexpRuleIds);
