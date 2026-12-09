import { describe, expect, it } from 'vitest';
import { PYTHON_RULES_IDS } from '../../rules/rule-hints.mts';
import RULE_IDS from './python-rule-ids.json' with { type: 'json' };

describe('python-rule-ids.json', () => {
  it('lists the python-rules ids in the order the rule hints do', () => {
    expect(RULE_IDS).toEqual(PYTHON_RULES_IDS);
  });
});
