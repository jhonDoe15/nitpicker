import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { lastName, subtree } from './support/names.mts';

const PARSER = /^(?:parse\w*|URL|RegExp|decodeURI|decodeURIComponent|BigInt|atob)$/u;
const CHECK = new RegExp(
  [
    '^(?:(?:is|has|can|supports|assert|validate|check|ensure)(?:[A-Z]\\w*)?',
    '|String|Number|Boolean|trim|toString|slice|split|replace|test|includes',
    '|startsWith|endsWith|toLowerCase|toUpperCase)$',
  ].join(''),
  'u',
);
const READS = /^(?:read|fetch|load)|^stringify$/u;

type Call = TSESTree.CallExpression | TSESTree.NewExpression;

function isCall(node: TSESTree.Node): node is Call {
  return node.type === AST_NODE_TYPES.CallExpression || node.type === AST_NODE_TYPES.NewExpression;
}

function isParse(node: TSESTree.Node): boolean {
  return isCall(node) && PARSER.test(lastName(node.callee) ?? '');
}

function feedsParse(node: TSESTree.Node, statement: TSESTree.Node): boolean {
  return ancestorsOf(node).some(
    (outer) => outer !== statement && contains(statement, outer) && isParse(outer),
  );
}

function onlyParses(statement: TSESTree.Node): boolean {
  return subtree(statement).every((node) => {
    if (node.type === AST_NODE_TYPES.AwaitExpression) {
      return false;
    }
    if (!isCall(node)) {
      return true;
    }
    const name = lastName(node.callee) ?? '';
    return (
      !READS.test(name) && (PARSER.test(name) || CHECK.test(name) || feedsParse(node, statement))
    );
  });
}

export function onlyParsesText(handler: TSESTree.CatchClause): boolean {
  const [first, ...rest] = handler.parent.block.body;
  if (first === undefined) {
    return false;
  }
  const answers =
    rest.length <= 1 &&
    rest.every(
      (next) =>
        next.type === AST_NODE_TYPES.ReturnStatement || next.type === AST_NODE_TYPES.IfStatement,
    );
  return subtree(first).some(isParse) && answers && [first, ...rest].every(onlyParses);
}
