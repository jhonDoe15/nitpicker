import { RULE_IDS } from '../../../policy.mts';
import type { FlowNode } from '../../decided/typed/decided-types.mts';
import { foundConditions, type FoundCondition } from '../condition-rows.mts';

/** What the engine finds in one function of a file, which tells it the language. */
export function decidedIn(tree: FlowNode, file = 'src/A.java'): readonly FoundCondition[] {
  const { found, crashes } = foundConditions(
    [{ id: `${file}#f()`, file, name: 'f()', final: false, tree }],
    { rule: RULE_IDS.decidedCondition, analyzerName: 'structure', isExcepted: () => false },
  );
  if (crashes.length > 0) {
    throw new Error(crashes.map(({ message }) => message).join('\n'));
  }
  return found;
}
