import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed } from '../../typed/node-views.mts';
import { TYPE_WRAPPERS, unwrapOf, type FunctionNode } from '../../typed/syntax-views.mts';
import { climbingName } from '../ancestors/parent-steps.mts';
import { isRecursive } from './recursion.mts';
import { visitedFunctions, type Visited } from './visitors.mts';
import {
  calledName,
  calleeName,
  functionName,
  nodesOutsideFunctions,
  nodesUnder,
  paramNames,
  shownName,
} from './walk-sites.mts';

const PARENT_LINKS = new Set(['parent', 'parentElement', 'parentNode', 'parentPath']);
const PARENT_CALLS = new Set(['getParent', 'getParentNode']);
const MEMO_READS = new Set(['get', 'has']);
const EXITS = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

type Loop = TSESTree.ForStatement | TSESTree.WhileStatement;

function memberOf(node: TSESTree.Node, param: string, names: ReadonlySet<string>): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier &&
    names.has(node.property.name) &&
    isIdentifierNamed(node.object, param)
  );
}

function checksParent(own: readonly TSESTree.Node[], param: string): boolean {
  return own.some(
    (node) =>
      memberOf(node, param, PARENT_LINKS) ||
      (node.type === AST_NODE_TYPES.CallExpression && memberOf(node.callee, param, PARENT_CALLS)),
  );
}

function stopsDescent(own: readonly TSESTree.Node[]): boolean {
  return own.some(
    (node) =>
      (node.type === AST_NODE_TYPES.ReturnStatement &&
        node.argument?.type === AST_NODE_TYPES.Literal &&
        node.argument.value === false) ||
      (node.type === AST_NODE_TYPES.CallExpression && calleeName(node) === 'skip'),
  );
}

function readsMemo(nodes: readonly TSESTree.Node[]): boolean {
  return nodes.some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      node.arguments.length > 0 &&
      MEMO_READS.has(String(calleeName(node))),
  );
}

function passesNode(call: TSESTree.CallExpression, param: string): boolean {
  return call.arguments.some((argument) => {
    const plain = unwrapOf(argument, TYPE_WRAPPERS);
    return (
      isIdentifierNamed(plain, param) ||
      (plain.type === AST_NODE_TYPES.MemberExpression &&
        !plain.computed &&
        isIdentifierNamed(plain.property, 'node') &&
        isIdentifierNamed(plain.object, param))
    );
  });
}

function recursiveHelpers(functions: readonly FunctionNode[]): Map<string, FunctionNode> {
  const named = functions.flatMap((fn) => {
    const name = functionName(fn);
    return name === undefined ? [] : [{ name, fn }];
  });
  const byName = Map.groupBy(named, (entry) => entry.name);
  const helpers = new Map<string, FunctionNode>();
  for (const { name, fn } of named) {
    const params = paramNames(fn);
    if (
      byName.get(name)?.length === 1 &&
      params !== undefined &&
      isRecursive(fn, name, params) &&
      !readsMemo(nodesUnder(fn.body))
    ) {
      helpers.set(name, fn);
    }
  }
  return helpers;
}

function walkCall(
  { fn, param }: Visited,
  own: readonly TSESTree.Node[],
  helpers: ReadonlyMap<string, FunctionNode>,
): { call: TSESTree.CallExpression; helper: string } | undefined {
  if (checksParent(own, param) || readsMemo(own)) {
    return undefined;
  }
  const found = own.flatMap((node) => {
    const name = node.type === AST_NODE_TYPES.CallExpression ? calledName(node) : undefined;
    const helper = name === undefined ? undefined : helpers.get(name);
    return node.type === AST_NODE_TYPES.CallExpression &&
      name !== undefined &&
      helper !== undefined &&
      helper !== fn &&
      passesNode(node, param)
      ? [{ call: node, helper: shownName(name) }]
      : [];
  });
  return found.reduce<(typeof found)[number] | undefined>(
    (earliest, walk) =>
      earliest === undefined || walk.call.range[0] < earliest.call.range[0] ? walk : earliest,
    undefined,
  );
}

function isNullish(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Literal && node.raw === 'null') ||
    isIdentifierNamed(node, 'undefined')
  );
}

function climbTest(loop: Loop, name: string): boolean {
  const { test } = loop;
  if (test === null) {
    return false;
  }
  if (isIdentifierNamed(test, name)) {
    return true;
  }
  return (
    test.type === AST_NODE_TYPES.BinaryExpression &&
    (test.operator === '!==' || test.operator === '!=') &&
    isIdentifierNamed(test.left, name) &&
    isNullish(test.right)
  );
}

function startsAtNode(own: readonly TSESTree.Node[], name: string, param: string): boolean {
  return (
    name === param ||
    own.some(
      (node) =>
        node.type === AST_NODE_TYPES.VariableDeclarator &&
        isIdentifierNamed(node.id, name) &&
        node.init !== null &&
        nodesUnder(node.init).some((inner) => isIdentifierNamed(inner, param)),
    )
  );
}

function climbs(own: readonly TSESTree.Node[], param: string): Loop[] {
  return own.filter((node): node is Loop => {
    if (node.type !== AST_NODE_TYPES.WhileStatement && node.type !== AST_NODE_TYPES.ForStatement) {
      return false;
    }
    const name = climbingName(node);
    return (
      name !== undefined &&
      climbTest(node, name) &&
      startsAtNode(own, name, param) &&
      !nodesUnder(node.body).some((inner) => EXITS.has(inner.type))
    );
  });
}

export const rule: TSESLint.RuleModule<'walkPerNode' | 'climbPerNode'> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow walking the whole subtree or every ancestor from a function that runs for every node of a tree',
    },
    schema: [],
    messages: {
      walkPerNode:
        'This function runs for every node of the tree and calls `{{helper}}`, which walks the whole subtree under the node again, so every level repeats the work of the levels below it: the cost grows with the square of the depth and one deep chain (a long `a + b + c + ...`) can take minutes. Act only at the outermost node (check whether the parent is part of the same chain), keep the answer per node in a map, or pass what the walk already knows down to the children.',
      climbPerNode:
        'This loop climbs from the node to the root, and its function runs for every node of the tree, so every level repeats the climb of the levels above it: the cost grows with the square of the depth. Stop at the first ancestor that answers, pass the depth or the enclosing node down the walk, or keep the answer per node.',
    },
  },
  create(context) {
    const functions: FunctionNode[] = [];
    return {
      ':function'(node: FunctionNode) {
        functions.push(node);
      },
      'Program:exit'() {
        const helpers = recursiveHelpers(functions);
        for (const visited of visitedFunctions(functions)) {
          const own = nodesOutsideFunctions(visited.fn.body);
          if (stopsDescent(own)) {
            continue;
          }
          const walk = walkCall(visited, own, helpers);
          if (walk !== undefined) {
            context.report({
              node: walk.call,
              messageId: 'walkPerNode',
              data: { helper: walk.helper },
            });
          }
          for (const loop of climbs(own, visited.param)) {
            context.report({ node: loop, messageId: 'climbPerNode' });
          }
        }
      },
    };
  },
};
