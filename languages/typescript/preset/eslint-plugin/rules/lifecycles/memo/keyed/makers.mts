import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  functionBinding,
  nameOf,
  nodesWithoutNested,
  variableNamed,
  type SourceCode,
} from '../../../typed/node-views.mts';
import {
  astChildren,
  functionName,
  isFunctionNode,
  unwrapExpression,
  type FunctionNode,
} from '../../scope/close-scopes.mts';

const HOOK_NAME = /^use[A-Z]/u;
const NESTED = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassBody,
]);

export function ownNodes(root: TSESTree.Node): TSESTree.Node[] {
  return nodesWithoutNested(root, NESTED, astChildren);
}

export function returnedFrom(fn: FunctionNode): TSESTree.Node[] {
  return fn.body.type === AST_NODE_TYPES.BlockStatement
    ? ownNodes(fn.body).flatMap((node) =>
        node.type === AST_NODE_TYPES.ReturnStatement && node.argument !== null
          ? [unwrapExpression(node.argument)]
          : [],
      )
    : [unwrapExpression(fn.body)];
}

function handsOut(value: TSESTree.Node, fn: FunctionNode): boolean {
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name === functionName(fn);
  }
  if (value.type === AST_NODE_TYPES.ObjectExpression) {
    return value.properties.some(
      (property) => property.type === AST_NODE_TYPES.Property && handsOut(property.value, fn),
    );
  }
  return value === fn;
}

function isMadeInCalls(sourceCode: SourceCode, maker: FunctionNode): boolean {
  const name = functionBinding(maker);
  const variable = name && variableNamed(sourceCode, name);
  return (variable?.references ?? []).some(({ identifier }) => {
    const { parent } = identifier;
    return (
      parent.type === AST_NODE_TYPES.CallExpression &&
      parent.callee === identifier &&
      ancestorsOf(parent).some(isFunctionNode)
    );
  });
}

export function outlivesItsMaker(
  sourceCode: SourceCode,
  at: TSESTree.Node,
  container: TSESTree.Node,
): boolean {
  if (!isFunctionNode(container)) {
    return container.type === AST_NODE_TYPES.Program || container.type === AST_NODE_TYPES.ClassBody;
  }
  const around = ancestorsOf(at).filter(isFunctionNode);
  const handed = around[around.indexOf(container) - 1];
  return (
    handed !== undefined &&
    around.at(-1) === container &&
    !HOOK_NAME.test(nameOf(functionBinding(container)) ?? '') &&
    returnedFrom(container).some((value) => handsOut(value, handed)) &&
    !isMadeInCalls(sourceCode, container)
  );
}
