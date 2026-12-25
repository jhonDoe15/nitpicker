import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { memberName, unwrapped } from '../repeated-runs.mts';

const READERS = new Set(['filter', 'find', 'findIndex', 'forEach', 'map', 'some']);
const PACKAGE = /^lodash(?:-es)?$/u;
const METHOD_MODULE = /^lodash(?:-es)?\/(\w+)$/u;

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
  return METHOD_MODULE.exec(source)?.[1];
}

export function methodOf(sourceCode: SourceCode, callee: TSESTree.Node): string | undefined {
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

export function readsAsLodashList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === node &&
    READERS.has(methodOf(sourceCode, unwrapped(parent.callee)) ?? '')
  );
}
