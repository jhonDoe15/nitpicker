import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ASSERTION_FORMS, unwrapOf } from '../typed/syntax-views.mts';
import { nodeChildren, type SourceCode } from '../typed/node-views.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { isPropertyName } from '../react/react-effects.mts';
import { firstDecision, numberOf, type Branch, type Comparator } from './comparator-outcomes.mts';
import { missingOperand, parts, presentOperand } from './missing-checks.mts';

type Texts = {
  readonly plain: (node: TSESTree.Node) => string;
  readonly swapped: (node: TSESTree.Node) => string;
};
type MissingSide = { readonly missing: string; readonly present: string };
type Difference = { readonly minuend: string; readonly subtrahend: string };

const EQUAL = new Set(['===', '==']);
const DIFFERENT = new Set(['!==', '!=']);
const EQUALITY_OPERATORS = new Set([...EQUAL, ...DIFFERENT]);

function identifiersIn(node: TSESTree.Node): TSESTree.Identifier[] {
  return [...depthFirst<TSESTree.Node>(node, nodeChildren)]
    .filter((each): each is TSESTree.Identifier => each.type === AST_NODE_TYPES.Identifier)
    .filter((each) => !isPropertyName(each))
    .sort((a, b) => a.range[0] - b.range[0]);
}

function textsOf(sourceCode: SourceCode, { left, right }: Comparator): Texts {
  const other = new Map([
    [left, right],
    [right, left],
  ]);
  function plain(node: TSESTree.Node): string {
    return sourceCode.getText(node);
  }
  function swapped(node: TSESTree.Node): string {
    let text = '';
    let [from] = node.range;
    for (const { name, range } of identifiersIn(node)) {
      text += sourceCode.text.slice(from, range[0]) + (other.get(name) ?? name);
      from = range[0] + name.length;
    }
    return text + sourceCode.text.slice(from, node.range[1]);
  }
  return { plain, swapped };
}

function comparisonKey(node: TSESTree.Node, textOf: Texts['plain']): string {
  if (node.type !== AST_NODE_TYPES.BinaryExpression || !EQUALITY_OPERATORS.has(node.operator)) {
    return textOf(node);
  }
  return JSON.stringify([node.operator, [textOf(node.left), textOf(node.right)].sort()]);
}

function isSymmetric(test: TSESTree.Node, { plain, swapped }: Texts): boolean {
  if (plain(test) === swapped(test)) {
    return false;
  }
  return (['&&', '||'] as const).some((operator) => {
    const tests = parts(test, operator);
    const keys = new Set(tests.map((each) => comparisonKey(each, plain)));
    return tests.every((each) => keys.has(comparisonKey(each, swapped)));
  });
}

function differenceOf(node: TSESTree.Node | undefined, { plain }: Texts): Difference | undefined {
  const value = node === undefined ? undefined : unwrapOf(node, ASSERTION_FORMS);
  return value?.type === AST_NODE_TYPES.BinaryExpression && value.operator === '-'
    ? { minuend: plain(value.left), subtrahend: plain(value.right) }
    : undefined;
}

function signOf(node: TSESTree.Node | undefined): number {
  return Math.sign(node === undefined ? 0 : (numberOf(unwrapOf(node, ASSERTION_FORMS)) ?? 0));
}

function comparesSides(
  test: TSESTree.Node,
  operators: ReadonlySet<string>,
  { plain, swapped }: Texts,
): boolean {
  return (['&&', '||'] as const)
    .flatMap((operator) => parts(test, operator))
    .some(
      (each) =>
        each.type === AST_NODE_TYPES.BinaryExpression &&
        operators.has(each.operator) &&
        plain(each.left) === swapped(each.right),
    );
}

function sameConstant({ test, outcome, otherwise }: Branch, texts: Texts): boolean {
  return (
    isSymmetric(test, texts) &&
    ((signOf(outcome) !== 0 && !comparesSides(test, EQUAL, texts)) ||
      (signOf(otherwise) !== 0 && !comparesSides(test, DIFFERENT, texts)))
  );
}

function oneSideMissing(test: TSESTree.Node, texts: Texts): MissingSide | undefined {
  const tests = parts(test, '&&');
  const missing = tests.map(missingOperand).find((operand) => operand !== undefined);
  const present = tests.map(presentOperand).find((operand) => operand !== undefined);
  if (missing === undefined || present === undefined || tests.length !== 2) {
    return undefined;
  }
  const found = { missing: texts.plain(missing), present: texts.plain(present) };
  return found.present === texts.swapped(missing) ? found : undefined;
}

function sameAsDifference({ test, outcome, otherwise }: Branch, texts: Texts): boolean {
  const side = oneSideMissing(test, texts);
  const difference = differenceOf(otherwise, texts);
  const sign = signOf(outcome);
  if (side === undefined || difference === undefined || sign === 0) {
    return false;
  }
  return (
    difference.minuend === (sign > 0 ? side.missing : side.present) &&
    difference.subtrahend === (sign > 0 ? side.present : side.missing)
  );
}

export function answersAlike(
  sourceCode: SourceCode,
  comparator: Comparator,
): TSESTree.Node | undefined {
  const decision = firstDecision(comparator.fn);
  const texts = textsOf(sourceCode, comparator);
  return decision !== undefined &&
    (sameConstant(decision, texts) || sameAsDifference(decision, texts))
    ? decision.node
    : undefined;
}
