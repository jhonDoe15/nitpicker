import * as astRuleIds from './ast-rule-ids.mts';
import * as codeRuleIds from './code-rule-ids.mts';
import * as dataRuleIds from './data-rule-ids.mts';
import * as runtimeRuleIds from './runtime-rule-ids.mts';
import * as testRuleIds from './test-rule-ids.mts';

export const PYTHON_RULE_IDS: readonly string[] = [
  astRuleIds,
  codeRuleIds,
  dataRuleIds,
  runtimeRuleIds,
  testRuleIds,
].flatMap((ids) => Object.values(ids));
