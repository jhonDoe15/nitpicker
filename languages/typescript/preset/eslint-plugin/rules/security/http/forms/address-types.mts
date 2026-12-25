import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { soleDefinition } from '../../../analysis/constant-resolution.mts';
import { nameOf } from '../../../typed/node-views.mts';
import { unwrapped, type Context } from '../../security-values.mts';

const { DefinitionType } = TSESLint.Scope;
const DECLARES = new Set<unknown>([DefinitionType.Parameter, DefinitionType.Variable]);
const URL_NAME = 'URL';

function isAddressType(type: TSESTree.TypeNode): boolean {
  return (
    type.type === AST_NODE_TYPES.TSStringKeyword ||
    (type.type === AST_NODE_TYPES.TSTypeReference && nameOf(type.typeName) === URL_NAME)
  );
}

function writtenType(context: Context, name: TSESTree.Identifier): TSESTree.TypeNode | undefined {
  const definition = soleDefinition(context, name);
  return definition !== undefined &&
    DECLARES.has(definition.type) &&
    definition.name.type === AST_NODE_TYPES.Identifier
    ? definition.name.typeAnnotation?.typeAnnotation
    : undefined;
}

export function isWrittenAddress(context: Context, node: TSESTree.Node): boolean {
  const target = unwrapped(node);
  if (target.type === AST_NODE_TYPES.NewExpression) {
    return nameOf(target.callee) === URL_NAME;
  }
  const type = target.type === AST_NODE_TYPES.Identifier ? writtenType(context, target) : undefined;
  return type?.type === AST_NODE_TYPES.TSUnionType
    ? type.types.every(isAddressType)
    : type !== undefined && isAddressType(type);
}
