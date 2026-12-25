import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  functionBinding,
  nameOf,
  nodesWithoutNested,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import {
  astChildren,
  functionName,
  isFunctionNode,
  unwrapExpression,
  type FunctionNode,
} from '../../scope/close-scopes.mts';
import { isMadeInCalls } from './owners/creations.mts';
import { isClassForOneOperation, isGivenOneOperation } from './owners/one-operation.mts';

const HOOK_NAME = /^use[A-Z]/u;
export const NESTED: ReadonlySet<string> = new Set<string>([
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

function valuesHandedOut(value: TSESTree.Node): TSESTree.Node[] {
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? value.properties.flatMap((property) =>
        property.type === AST_NODE_TYPES.Property ? [property.value] : [],
      )
    : [];
}

export type HandedOut = ReadonlySet<TSESTree.Node | string | undefined>;

export function handedOutBy(container: TSESTree.Node): HandedOut {
  const values = isFunctionNode(container) ? returnedFrom(container) : [];
  return new Set(
    values
      .flatMap((value) => [...depthFirst(value, valuesHandedOut)])
      .map((node) => (node.type === AST_NODE_TYPES.Identifier ? node.name : node)),
  );
}

function isLastingFunction(sourceCode: SourceCode, maker: FunctionNode): boolean {
  return !(
    HOOK_NAME.test(String(nameOf(functionBinding(maker)))) ||
    isGivenOneOperation(maker) ||
    isMadeInCalls(sourceCode, maker)
  );
}

export function isLastingOwner(sourceCode: SourceCode, container: TSESTree.Node): boolean {
  if (container.type === AST_NODE_TYPES.ClassBody) {
    return !(
      isClassForOneOperation(sourceCode, container) || isMadeInCalls(sourceCode, container.parent)
    );
  }
  return isFunctionNode(container)
    ? isLastingFunction(sourceCode, container)
    : container.type === AST_NODE_TYPES.Program;
}

export function isStoredAfterReturn(
  at: TSESTree.Node,
  container: TSESTree.Node,
  handedOut: HandedOut,
): boolean {
  if (!isFunctionNode(container)) {
    return true;
  }
  const [outermost, handed] = ancestorsOf(at).filter(isFunctionNode).toReversed();
  return (
    handed !== undefined &&
    outermost === container &&
    (handedOut.has(handed) || handedOut.has(functionName(handed)))
  );
}
