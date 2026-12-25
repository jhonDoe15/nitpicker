import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  depthFirst,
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
const ONE_OPERATION =
  /^(?:abortSignal|context|ctx|deadline|req|request|signal|transaction|trx|tx)$/u;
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

function valuesHandedOut(value: TSESTree.Node): TSESTree.Node[] {
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? value.properties.flatMap((property) =>
        property.type === AST_NODE_TYPES.Property ? [property.value] : [],
      )
    : [];
}

function handsOut(value: TSESTree.Node, fn: FunctionNode): boolean {
  return [...depthFirst(value, valuesHandedOut)].some(
    (node) =>
      node === fn || (node.type === AST_NODE_TYPES.Identifier && node.name === functionName(fn)),
  );
}

type Maker = FunctionNode | TSESTree.ClassDeclaration | TSESTree.ClassExpression;

function namesOf(sourceCode: SourceCode, maker: Maker): TSESTree.Node[] {
  if (maker.type === AST_NODE_TYPES.ClassDeclaration) {
    return sourceCode
      .getDeclaredVariables(maker)
      .flatMap(({ references }) => references.map(({ identifier }) => identifier));
  }
  const name = functionBinding(maker);
  const variable = name && variableNamed(sourceCode, name);
  return (variable?.references ?? []).map(({ identifier }) => identifier);
}

function isMadeInCalls(sourceCode: SourceCode, maker: Maker): boolean {
  return namesOf(sourceCode, maker).some((identifier) => {
    const { parent } = identifier;
    return (
      (parent?.type === AST_NODE_TYPES.CallExpression ||
        parent?.type === AST_NODE_TYPES.NewExpression) &&
      parent.callee === identifier &&
      ancestorsOf(parent).some(isFunctionNode)
    );
  });
}

function servesOneOperation(maker: FunctionNode | undefined): boolean {
  return (maker?.params ?? []).some((parameter) => {
    const named =
      parameter.type === AST_NODE_TYPES.TSParameterProperty ? parameter.parameter : parameter;
    return ONE_OPERATION.test(String(nameOf(named)));
  });
}

function constructorOf(body: TSESTree.ClassBody): FunctionNode | undefined {
  const made = body.body.find(
    (member) =>
      member.type === AST_NODE_TYPES.MethodDefinition &&
      member.kind === 'constructor' &&
      isFunctionNode(member.value),
  );
  return made?.type === AST_NODE_TYPES.MethodDefinition && isFunctionNode(made.value)
    ? made.value
    : undefined;
}

function handsOutAround(at: TSESTree.Node, maker: FunctionNode): boolean {
  const [outermost, handed] = ancestorsOf(at).filter(isFunctionNode).toReversed();
  return (
    handed !== undefined &&
    outermost === maker &&
    returnedFrom(maker).some((value) => handsOut(value, handed))
  );
}

function isLastingMaker(sourceCode: SourceCode, maker: FunctionNode): boolean {
  return !(
    HOOK_NAME.test(String(nameOf(functionBinding(maker)))) ||
    servesOneOperation(maker) ||
    isMadeInCalls(sourceCode, maker)
  );
}

export function outlivesItsMaker(
  sourceCode: SourceCode,
  at: TSESTree.Node,
  container: TSESTree.Node,
): boolean {
  if (container.type === AST_NODE_TYPES.ClassBody) {
    return !(
      servesOneOperation(constructorOf(container)) || isMadeInCalls(sourceCode, container.parent)
    );
  }
  return isFunctionNode(container)
    ? handsOutAround(at, container) && isLastingMaker(sourceCode, container)
    : container.type === AST_NODE_TYPES.Program;
}
