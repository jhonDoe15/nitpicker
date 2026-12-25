import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { functionBinding, nameOf, type SourceCode } from '../../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../../shared/traversal.mts';
import { variableNamed, ancestorsOf } from '../../../../analysis/ancestry/ancestry.mts';
import { astChildren, isFunctionNode, type FunctionNode } from '../../../scope/close-scopes.mts';

type ClassNode = TSESTree.ClassDeclaration | TSESTree.ClassExpression;
type Maker = FunctionNode | ClassNode;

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

function namedCreations(sourceCode: SourceCode, maker: Maker): TSESTree.Node[] {
  return namesOf(sourceCode, maker).flatMap((identifier) => {
    const { parent } = identifier;
    return (parent?.type === AST_NODE_TYPES.CallExpression ||
      parent?.type === AST_NODE_TYPES.NewExpression) &&
      parent.callee === identifier
      ? [parent]
      : [];
  });
}

function isOwnClass(object: TSESTree.Node, { id }: ClassNode): boolean {
  return (
    object.type === AST_NODE_TYPES.ThisExpression || (id !== null && nameOf(object) === id.name)
  );
}

function methodCreations({ key, parent }: TSESTree.MethodDefinition): TSESTree.Node[] {
  return [...depthFirst<TSESTree.Node>(parent, astChildren)].filter(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      !node.callee.computed &&
      node.callee.property.type === key.type &&
      nameOf(node.callee.property) === nameOf(key) &&
      isOwnClass(node.callee.object, parent.parent),
  );
}

function creationsOf(sourceCode: SourceCode, maker: Maker): TSESTree.Node[] {
  return maker.parent.type === AST_NODE_TYPES.MethodDefinition
    ? methodCreations(maker.parent)
    : namedCreations(sourceCode, maker);
}

function isConstructor(node: TSESTree.Node): node is TSESTree.MethodDefinition {
  return node.type === AST_NODE_TYPES.MethodDefinition && node.kind === 'constructor';
}

function classHolding(creation: TSESTree.Node): ClassNode[] {
  const member = ancestorsOf(creation).find(
    (node) => node.type === AST_NODE_TYPES.PropertyDefinition || isConstructor(node),
  );
  return member !== undefined && 'static' in member && !member.static ? [member.parent.parent] : [];
}

function isPerCall(creation: TSESTree.Node, maker: Maker): boolean {
  const around = ancestorsOf(creation);
  return (
    around.some(isFunctionNode) &&
    !(maker.parent.type === AST_NODE_TYPES.MethodDefinition && around.some(isConstructor))
  );
}

export function isMadeInCalls(sourceCode: SourceCode, maker: Maker): boolean {
  const makers = new Set<Maker>([maker]);
  for (const current of makers) {
    const creations = creationsOf(sourceCode, current);
    if (creations.some((creation) => isPerCall(creation, current))) {
      return true;
    }
    for (const holder of creations.flatMap(classHolding)) {
      makers.add(holder);
    }
  }
  return false;
}
