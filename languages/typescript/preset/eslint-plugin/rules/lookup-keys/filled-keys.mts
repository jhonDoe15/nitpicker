import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant } from '../analysis/constant-resolution.mts';
import { depthFirst, nodeChildren, type SourceCode } from '../typed/node-views.mts';
import { compositeParts } from './key-shapes.mts';

type Context = { readonly sourceCode: SourceCode };

const FILLING_METHODS = new Set(['set', 'add']);

function holdsJoinedText(context: Context, value: TSESTree.Node): boolean {
  return [...depthFirst<TSESTree.Node>(resolveConstant(context, value), nodeChildren)].some(
    (node) => compositeParts(context, node) !== undefined,
  );
}

function constructorContents(
  definition: TSESLint.Scope.Definition | undefined,
): readonly TSESTree.Node[] | undefined {
  if (definition?.type !== TSESLint.Scope.DefinitionType.Variable) {
    return undefined;
  }
  const { init } = definition.node;
  return definition.parent.kind === 'const' && init?.type === AST_NODE_TYPES.NewExpression
    ? init.arguments.slice(0, 1)
    : undefined;
}

function filledKey(identifier: TSESTree.Node): TSESTree.Node | undefined {
  const member = identifier.parent;
  if (
    member?.type !== AST_NODE_TYPES.MemberExpression ||
    member.object !== identifier ||
    member.property.type !== AST_NODE_TYPES.Identifier ||
    !FILLING_METHODS.has(member.property.name) ||
    member.parent.type !== AST_NODE_TYPES.CallExpression
  ) {
    return undefined;
  }
  return member.parent.arguments[0];
}

export function filledWithoutJoinedKeys(context: Context, collection: TSESTree.Node): boolean {
  if (collection.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const variable = findVariable(context, collection, collection.name);
  const contents = constructorContents(variable?.defs[0]);
  if (variable === undefined || contents === undefined) {
    return false;
  }
  const filled = variable.references.flatMap((reference) => {
    const key = filledKey(reference.identifier as TSESTree.Node);
    return key === undefined ? [] : [key];
  });
  const values = [...contents, ...filled];
  return values.length > 0 && !values.some((value) => holdsJoinedText(context, value));
}
