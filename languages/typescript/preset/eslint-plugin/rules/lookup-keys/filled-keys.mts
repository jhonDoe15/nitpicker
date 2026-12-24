import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  resolveFunction,
} from '../analysis/constant-resolution.mts';
import { isHandedOn } from '../analysis/mutations/changed-uses.mts';
import { depthFirst, nodeChildren, type SourceCode } from '../typed/node-views.mts';
import { compositeParts } from './key-shapes.mts';

type Context = { readonly sourceCode: SourceCode };

const FILLING_METHODS = new Set(['set', 'add']);

const MAX_DEPTH = 3;

function sourcesOf(context: Context, node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type !== AST_NODE_TYPES.Identifier) {
    return [];
  }
  const variable = findVariable(context, node, node.name);
  const writes = (variable?.references ?? []).flatMap(
    (reference) => (reference.writeExpr ?? []) as TSESTree.Node | TSESTree.Node[],
  );
  const definition = variable?.defs[0];
  return definition?.type === TSESLint.Scope.DefinitionType.FunctionName
    ? [...writes, definition.node as TSESTree.Node]
    : writes;
}

function holdsJoinedText(context: Context, value: TSESTree.Node, depth = 0): boolean {
  return [...depthFirst<TSESTree.Node>(resolveConstant(context, value), nodeChildren)].some(
    (node) =>
      compositeParts(context, node) !== undefined ||
      (depth < MAX_DEPTH &&
        sourcesOf(context, node).some((source) => holdsJoinedText(context, source, depth + 1))),
  );
}

function isDefinedHere(context: Context, callee: TSESTree.Node): boolean {
  const resolved = resolveFunction(context, callee);
  return resolved !== undefined && resolved.type !== AST_NODE_TYPES.TSDeclareFunction;
}

function callsElsewhere(context: Context, key: TSESTree.Node): boolean {
  return [...depthFirst<TSESTree.Node>(resolveConstant(context, key), nodeChildren)].some(
    (node) => node.type === AST_NODE_TYPES.CallExpression && !isDefinedHere(context, node.callee),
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
  if (variable === undefined || contents === undefined || isHandedOn(context, collection)) {
    return false;
  }
  const filled = variable.references.flatMap((reference) => {
    const key = filledKey(reference.identifier as TSESTree.Node);
    return key === undefined ? [] : [key];
  });
  const values = [...contents, ...filled];
  return (
    values.length > 0 &&
    !values.some((value) => holdsJoinedText(context, value)) &&
    !filled.some((key) => callsElsewhere(context, key))
  );
}
