import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { type FunctionNode, TYPE_WRAPPERS } from '../../typed/syntax-views.mts';
import { lastName, memberName, patternNames, subtree, unwrap } from './support/names.mts';

export const SHAPE_MEMBERS: ReadonlySet<string> = new Set(['message', 'stack', 'cause']);
const NOTHING: ReadonlySet<string> = new Set(['null', 'undefined']);
const EQUALITY: ReadonlySet<string> = new Set(['===', '!==', '==', '!=']);
const PASSED_ON: ReadonlySet<string> = new Set<string>([
  ...TYPE_WRAPPERS,
  AST_NODE_TYPES.UnaryExpression,
  AST_NODE_TYPES.LogicalExpression,
]);

function reads(node: TSESTree.Node, taken: ReadonlySet<string>): boolean {
  const { parent } = node;
  const property =
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    !parent.computed &&
    parent.property === node;
  return node.type === AST_NODE_TYPES.Identifier && !property && taken.has(node.name);
}

function namesTakenBy(node: TSESTree.Node, taken: ReadonlySet<string>): string[] {
  if (node.type !== AST_NODE_TYPES.VariableDeclarator || node.init === null) {
    return [];
  }
  return subtree(node.init).some((each) => reads(each, taken)) ? patternNames(node.id) : [];
}

function takenNames(helper: FunctionNode): ReadonlySet<string> {
  const taken = new Set(helper.params.flatMap(patternNames));
  for (const node of subtree(helper)) {
    for (const name of namesTakenBy(node, taken)) {
      taken.add(name);
    }
  }
  return taken;
}

function written(side: TSESTree.Node): string {
  const value = unwrap(side);
  if (value.type === AST_NODE_TYPES.Literal) {
    return value.raw;
  }
  return value.type === AST_NODE_TYPES.Identifier ? value.name : '';
}

function comparesShape(comparison: TSESTree.BinaryExpression): boolean {
  const { operator, left, right } = comparison;
  if (operator === 'in') {
    return left.type === AST_NODE_TYPES.Literal && SHAPE_MEMBERS.has(String(left.value));
  }
  return (
    operator === 'instanceof' ||
    (EQUALITY.has(operator) && [left, right].some((side) => NOTHING.has(written(side))))
  );
}

function shapeAnswer(outer: TSESTree.Node): boolean | undefined {
  if (outer.type === AST_NODE_TYPES.MemberExpression) {
    return SHAPE_MEMBERS.has(memberName(outer) ?? '');
  }
  if (outer.type === AST_NODE_TYPES.BinaryExpression) {
    return comparesShape(outer);
  }
  const typed = outer.type === AST_NODE_TYPES.UnaryExpression && outer.operator === 'typeof';
  return typed ? true : undefined;
}

function asksOnlyShape(value: TSESTree.Node, test: TSESTree.Node): boolean {
  let inner = value;
  for (const outer of ancestorsOf(value)) {
    if (inner === test) {
      return true;
    }
    const answer = shapeAnswer(outer);
    if (answer !== undefined) {
      return answer;
    }
    if (!PASSED_ON.has(outer.type)) {
      return false;
    }
    inner = outer;
  }
  return false;
}

export function tellsApart(test: TSESTree.Node, helper: FunctionNode): boolean {
  const taken = takenNames(helper);
  return subtree(test).some((node) => {
    const classed =
      node.type === AST_NODE_TYPES.BinaryExpression &&
      node.operator === 'instanceof' &&
      lastName(node.right) !== 'Error';
    return classed || (reads(node, taken) && !asksOnlyShape(node, test));
  });
}
