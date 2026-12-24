import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nodeChildren, nodesWithoutNested } from '../../typed/node-views.mts';
import { TYPE_WRAPPERS, unwrapOf, type FunctionNode } from '../../typed/syntax-views.mts';

const functionTypes = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const listMethods = new Set(['filter', 'map', 'flatMap', 'toSorted', 'toReversed']);
const objectListings = new Set(['keys', 'values', 'entries', 'fromEntries']);
const orderings = new Set(['sort', 'reverse']);

export function plainExpression(node: TSESTree.Node): TSESTree.Node {
  return unwrapOf(node, TYPE_WRAPPERS);
}

function freshCall(call: TSESTree.CallExpression): string | undefined {
  const callee = plainExpression(call.callee);
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return freshResult(callee.object, callee.property.name);
}

function freshResult(object: TSESTree.Node, method: string): string | undefined {
  const isObjectListing =
    object.type === AST_NODE_TYPES.Identifier &&
    object.name === 'Object' &&
    objectListings.has(method);
  if (isObjectListing) {
    const shape = method === 'fromEntries' ? 'object' : 'array';
    return `the new ${shape} from \`Object.${method}(...)\``;
  }
  const reorderedCopy =
    orderings.has(method) && plainExpression(object).type === AST_NODE_TYPES.ArrayExpression;
  return listMethods.has(method) || reorderedCopy
    ? `the new array from \`.${method}(...)\``
    : undefined;
}

export function freshValue(node: TSESTree.Node): string | undefined {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.ObjectExpression) {
    return 'a new object';
  }
  if (plain.type === AST_NODE_TYPES.ArrayExpression) {
    return 'a new array';
  }
  return plain.type === AST_NODE_TYPES.CallExpression ? freshCall(plain) : undefined;
}

export function branchesOf(node: TSESTree.Node): TSESTree.Node[] {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.ConditionalExpression) {
    return [...branchesOf(plain.consequent), ...branchesOf(plain.alternate)];
  }
  return plain.type === AST_NODE_TYPES.LogicalExpression && plain.operator !== '&&'
    ? [...branchesOf(plain.left), ...branchesOf(plain.right)]
    : [plain];
}

function isFunctionResult(node: TSESTree.Node): boolean {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.LogicalExpression) {
    return isFunctionResult(plain.right);
  }
  if (plain.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = plainExpression(plain.callee);
  return !(
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'get'
  );
}

function selectedBranches(node: TSESTree.Node): TSESTree.Node[] {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.LogicalExpression && plain.operator !== '&&') {
    const fallback = isFunctionResult(plain.left) ? [] : selectedBranches(plain.right);
    return [...selectedBranches(plain.left), ...fallback];
  }
  return plain.type === AST_NODE_TYPES.ConditionalExpression
    ? [...selectedBranches(plain.consequent), ...selectedBranches(plain.alternate)]
    : [plain];
}

export function freshBranch(node: TSESTree.Node): string | undefined {
  return selectedBranches(node)
    .map((branch) => freshValue(branch))
    .find((described) => described !== undefined);
}

export function returnedExpressions(fn: FunctionNode): TSESTree.Node[] {
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return [fn.body];
  }
  return nodesWithoutNested(fn.body, functionTypes, nodeChildren).flatMap((node) =>
    node.type === AST_NODE_TYPES.ReturnStatement && node.argument !== null ? [node.argument] : [],
  );
}

export function freshReturn(
  fn: FunctionNode,
  describe: (node: TSESTree.Node) => string | undefined = freshValue,
): string | undefined {
  return returnedExpressions(fn)
    .map((expression) => describe(expression))
    .find((described) => described !== undefined);
}
