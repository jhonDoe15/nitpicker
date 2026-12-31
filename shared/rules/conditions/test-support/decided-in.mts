import { RULE_IDS } from '../../../policy.mts';
import { block, node, NONE } from './flow-nodes.mts';
import type { DecidedUnit, FlowNode } from '../typed/decided-types.mts';
import {
  conditionAnswer,
  type ConditionAnswer,
  type FoundCondition,
  type FoundShorter,
  type FoundSlip,
} from '../condition-rows.mts';

/** One function of a file, which tells the engine the language. */
export function unitOf(tree: FlowNode, file = 'src/A.java', name = 'f()'): DecidedUnit {
  return { id: `${file}#${name}`, file, name, final: false, tree };
}

/** A function whose parameters have the types. */
export function typedFunction(
  types: Readonly<Record<string, string>>,
  ...statements: FlowNode[]
): FlowNode {
  const parameters = Object.entries(types).map(([name, type]) =>
    node(
      'parameter',
      {},
      node('type', { value: type }),
      node('name', { value: name, text: name, binding: 'bound' }),
    ),
  );
  return node('function', {}, NONE, node('parameters', {}, ...parameters), block(...statements));
}

function answered(units: readonly DecidedUnit[], rule: string): ConditionAnswer {
  const answer = conditionAnswer(units, { rules: [rule], isExcepted: () => false });
  if (answer.crashes.length > 0) {
    throw new Error(answer.crashes.map(({ error }) => String(error)).join('\n'));
  }
  return answer;
}

/** What the engine finds decided in the units. */
export function decidedInUnits(units: readonly DecidedUnit[]): readonly FoundCondition[] {
  return answered(units, RULE_IDS.decidedCondition).decided;
}

/** What the engine finds decided in one function of a file. */
export function decidedIn(tree: FlowNode, file?: string): readonly FoundCondition[] {
  return decidedInUnits([unitOf(tree, file)]);
}

/** The integer slips the engine finds in one function of a file. */
export function slipsIn(tree: FlowNode, file?: string, name?: string): readonly FoundSlip[] {
  return answered([unitOf(tree, file, name)], RULE_IDS.integerSlip).slips;
}

/** The numbers read wrongly from a result that the engine finds in one function of a file. */
export function resultSlipsIn(tree: FlowNode, file?: string): readonly FoundSlip[] {
  return answered([unitOf(tree, file)], RULE_IDS.resultSlip).slips;
}

/** The conditions the engine writes shorter in one function of a file. */
export function shorterIn(tree: FlowNode, file?: string): readonly FoundShorter[] {
  return answered([unitOf(tree, file)], RULE_IDS.shorterCondition).shorter;
}
