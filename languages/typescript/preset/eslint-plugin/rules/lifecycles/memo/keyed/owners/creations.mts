import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  functionBinding,
  variableNamed,
  type SourceCode,
} from '../../../../typed/node-views.mts';
import { isFunctionNode, type FunctionNode } from '../../../scope/close-scopes.mts';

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

function creationsOf(sourceCode: SourceCode, maker: Maker): TSESTree.Node[] {
  return namesOf(sourceCode, maker).flatMap((identifier) => {
    const { parent } = identifier;
    return (parent?.type === AST_NODE_TYPES.CallExpression ||
      parent?.type === AST_NODE_TYPES.NewExpression) &&
      parent.callee === identifier
      ? [parent]
      : [];
  });
}

function classHolding(creation: TSESTree.Node): ClassNode[] {
  const field = ancestorsOf(creation).find(
    (node) => node.type === AST_NODE_TYPES.PropertyDefinition,
  );
  return field?.type === AST_NODE_TYPES.PropertyDefinition && !field.static
    ? [field.parent.parent]
    : [];
}

export function isMadeInCalls(sourceCode: SourceCode, maker: Maker): boolean {
  const makers = new Set<Maker>([maker]);
  for (const current of makers) {
    const creations = creationsOf(sourceCode, current);
    if (creations.some((creation) => ancestorsOf(creation).some(isFunctionNode))) {
      return true;
    }
    for (const holder of creations.flatMap(classHolding)) {
      makers.add(holder);
    }
  }
  return false;
}
