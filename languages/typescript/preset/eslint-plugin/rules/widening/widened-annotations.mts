import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

export type WideningKind = 'dictionary' | 'opaque';

const OPEN_KEY_NAMES = new Set(['PropertyKey']);
const KNOWN_VALUES = new Set<string>([
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassExpression,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.NewExpression,
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.TemplateLiteral,
]);

function isOpenKey(key: TSESTree.TypeNode | undefined): boolean {
  if (
    key?.type === AST_NODE_TYPES.TSStringKeyword ||
    key?.type === AST_NODE_TYPES.TSNumberKeyword
  ) {
    return true;
  }
  return (
    key?.type === AST_NODE_TYPES.TSTypeReference &&
    key.typeName.type === AST_NODE_TYPES.Identifier &&
    OPEN_KEY_NAMES.has(key.typeName.name)
  );
}

function isOpenRecord(annotation: TSESTree.TSTypeReference): boolean {
  const { typeName, typeArguments } = annotation;
  return (
    typeName.type === AST_NODE_TYPES.Identifier &&
    typeName.name === 'Record' &&
    isOpenKey(typeArguments?.params[0])
  );
}

function isIndexOnly(literal: TSESTree.TSTypeLiteral): boolean {
  return (
    literal.members.length > 0 &&
    literal.members.every(
      (member) =>
        member.type === AST_NODE_TYPES.TSIndexSignature &&
        member.parameters.every(
          (parameter) =>
            parameter.type === AST_NODE_TYPES.Identifier &&
            isOpenKey(parameter.typeAnnotation?.typeAnnotation),
        ),
    )
  );
}

const OPAQUE_TYPES = new Set<string>([
  AST_NODE_TYPES.TSUnknownKeyword,
  AST_NODE_TYPES.TSObjectKeyword,
]);

export function wideningKind(annotation: TSESTree.TypeNode): WideningKind | undefined {
  if (OPAQUE_TYPES.has(annotation.type)) {
    return 'opaque';
  }
  if (annotation.type === AST_NODE_TYPES.TSTypeLiteral) {
    if (annotation.members.length === 0) {
      return 'opaque';
    }
    return isIndexOnly(annotation) ? 'dictionary' : undefined;
  }
  const isRecord = annotation.type === AST_NODE_TYPES.TSTypeReference && isOpenRecord(annotation);
  return isRecord ? 'dictionary' : undefined;
}

export function isEmptyCollection(value: TSESTree.Expression): boolean {
  return (
    (value.type === AST_NODE_TYPES.ObjectExpression && value.properties.length === 0) ||
    (value.type === AST_NODE_TYPES.ArrayExpression && value.elements.length === 0)
  );
}

export function hasWrittenKeys(value: TSESTree.Expression): boolean {
  return (
    value.type === AST_NODE_TYPES.ObjectExpression &&
    value.properties.length > 0 &&
    value.properties.every(
      (property) => property.type === AST_NODE_TYPES.Property && !property.computed,
    )
  );
}

export function isLiteralValue(value: TSESTree.Expression): boolean {
  return KNOWN_VALUES.has(value.type) && !isEmptyCollection(value);
}
