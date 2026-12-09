import RULE_IDS from './python-rule-ids.json' with { type: 'json' };
import { RULES_TOOL } from './rules-tool.mts';

const SCRIPT_RULES = new Set<string>(RULE_IDS);
const RUFF_RULES = new Set([
  'BLE001',
  'ERA001',
  'PLR2004',
  'PLW0602',
  'PLW0603',
  'S102',
  'S307',
  'S602',
  'S604',
  'S605',
  'T201',
  'T203',
]);

export function isPythonTouchedRule(rule: string, finding?: { readonly tool?: string }): boolean {
  if (finding?.tool === RULES_TOOL) {
    return SCRIPT_RULES.has(rule);
  }
  return finding?.tool === 'ruff' && RUFF_RULES.has(rule);
}
