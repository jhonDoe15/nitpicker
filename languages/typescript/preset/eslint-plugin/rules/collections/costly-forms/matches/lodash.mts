import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed, type SourceCode } from '../../../typed/node-views.mts';
import { memberName, unwrapped } from '../repeated-runs.mts';
import { callbackComparison, isConstantValue, type Comparison } from './comparison.mts';

const METHODS = new Set(['filter', 'find', 'findIndex', 'some']);
const READERS = new Set([...METHODS, 'forEach', 'map']);
const PACKAGE = /^lodash(?:-es)?$/u;
const METHOD_MODULE = /^lodash(?:-es)?\/(\w+)$/u;

export type LodashLookup = {
  readonly list: TSESTree.Node;
  readonly method: string;
  readonly comparison: Comparison;
};

function importOf(sourceCode: SourceCode, identifier: TSESTree.Identifier) {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  if (definition?.type !== TSESLint.Scope.DefinitionType.ImportBinding) {
    return undefined;
  }
  const declaration = definition.parent;
  return declaration.type === AST_NODE_TYPES.ImportDeclaration
    ? { specifier: definition.node, source: declaration.source.value }
    : undefined;
}

function isWholeImport(specifier: TSESTree.Node): boolean {
  return (
    specifier.type === AST_NODE_TYPES.ImportDefaultSpecifier ||
    specifier.type === AST_NODE_TYPES.ImportNamespaceSpecifier
  );
}

function namedMethod(sourceCode: SourceCode, identifier: TSESTree.Identifier): string | undefined {
  const found = importOf(sourceCode, identifier);
  if (found === undefined) {
    return undefined;
  }
  const { specifier, source } = found;
  if (specifier.type === AST_NODE_TYPES.ImportSpecifier) {
    const { imported } = specifier;
    return PACKAGE.test(source) && imported.type === AST_NODE_TYPES.Identifier
      ? imported.name
      : undefined;
  }
  return isWholeImport(specifier) ? METHOD_MODULE.exec(source)?.[1] : undefined;
}

function methodOf(sourceCode: SourceCode, callee: TSESTree.Node): string | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return namedMethod(sourceCode, callee);
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const object = unwrapped(callee.object);
  const found =
    object.type === AST_NODE_TYPES.Identifier ? importOf(sourceCode, object) : undefined;
  return found && PACKAGE.test(found.source) && isWholeImport(found.specifier)
    ? memberName(callee)
    : undefined;
}

function single(key: string, value: TSESTree.Node): Comparison | undefined {
  return isConstantValue(value) ? undefined : { keys: [key], compared: [value] };
}

function objectComparison(matcher: TSESTree.ObjectExpression): Comparison | undefined {
  const [only, more] = matcher.properties;
  if (more !== undefined || only?.type !== AST_NODE_TYPES.Property || only.computed) {
    return undefined;
  }
  const { key, value } = only;
  return key.type === AST_NODE_TYPES.Identifier ? single(key.name, value) : undefined;
}

function pairComparison(matcher: TSESTree.ArrayExpression): Comparison | undefined {
  const [key, value, more] = matcher.elements;
  return more === undefined &&
    key?.type === AST_NODE_TYPES.Literal &&
    typeof key.value === 'string' &&
    value
    ? single(key.value, value)
    : undefined;
}

function matcherComparison(matcher: TSESTree.Node): Comparison | undefined {
  if (matcher.type === AST_NODE_TYPES.ObjectExpression) {
    return objectComparison(matcher);
  }
  return matcher.type === AST_NODE_TYPES.ArrayExpression
    ? pairComparison(matcher)
    : callbackComparison(matcher);
}

export function lodashLookup(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): LodashLookup | undefined {
  const method = methodOf(sourceCode, unwrapped(call.callee));
  const [list, matcher, more] = call.arguments;
  if (method === undefined || !METHODS.has(method) || !list || !matcher || more !== undefined) {
    return undefined;
  }
  const comparison = matcherComparison(matcher);
  return comparison && { list: unwrapped(list), method, comparison };
}

export function readsAsLodashList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === node &&
    READERS.has(methodOf(sourceCode, unwrapped(parent.callee)) ?? '')
  );
}
